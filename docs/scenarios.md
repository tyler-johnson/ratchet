# Scenarios

Status: draft 2. These become executable. If the kernel needs a special case for one, the model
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
| A49 | A group adopts a weak constitution | Adopted. Strength reported once in force, and computable from every proof |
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
| A168 | An event in another encoding of its content, signed by its own key; a verdict whose `at` is a number | Not an event |
| A169 | The version moves on; a lower block naming a proposal keeps only a first report under the new version, a higher one under the old names it too, and a checker with the old version alone is asked the decision | Held. Its own answer, the higher landing, is held by it and refused by a full checker |
| A170 | A report names another commons' proposal, before and at its pin, also under a version the checker lacks | Unmatched, naming that proposal, with no judgment. Decisions reading its block are proved as usual |
| A171 | A landing that left out a rule change is asked as a decision from the report and from the pin; another, pinned, from a later reach | Landed and provisional, then never carried out and closed; claimed final, refused. Once pinned, final and the same later |
| A172 | A held charter block beside an unrelated non-event, at any claimed time and in any order; two non-events; a non-event citing a held block | Not an event, naming the lowest id that fails in its own reach. Citing a held block, held |
| A173 | A signed ruling with no target, with a reference elsewhere missing too | Not an event, found before any reference is followed |
| A174 | A vouch citing nothing, alone and in a proof, also beside its seat's block; one citing its seat's block | Not an event; an event, and the block is in its proof |
| A175 | The same anchors, base and question proved twice; other bases | The same bytes; another proof for each base, each accepted |
| A176 | A proof with no base, short its anchor or an event, to a checker that holds them | Refused as by a checker that holds nothing |
| A177 | A verdict true only through a waiver, and a proof of its truth without the mark | True, with the waiver's mark and closed bare; without the mark, refused |
| A178 | A question out of form from another ledger; too many events out of order; a delta with an extra event and one missing | Malformed; too large; extra |
| A179 | A charter holding an `ended/` entry, and evidence whose slice reads it, admitted in different orders | Accepted with one answer in every order |
| A180 | A waiver of a proposal's own standing obligation lands it, and the obligation binds a later proposal in its region and closes it | Closed, open bare, marked by the waiver; the obligation binds it only with rulings. Its block is unmatched, matched bare. Without the waiver, open and matched, nothing marked. A block making more than its proposal is unmatched bare too |
| A181 | A set-aside of a pass sinks a proposal's block, keeping its standing obligation off a later one | Open, closed bare, marked by the set-aside; the obligation binds it only bare |
| A182 | A proposal makes the same change as one landed only through a waiver, without having seen that landing; an unrelated block below was sunk by a set-aside | Closed as carried out, open bare, marked by the waiver alone |
| A183 | A proposal lands only through a waiver, and its obligation is met afterwards | Closed as carried out, keeping its landed judgment. Bare it was never carried out, and where it stands it is open bare, so it is marked by the waiver |
| A184 | A waiver below that changed nothing, or whose block is matched bare too; a ruling below that the judgment doesn't read | Nothing marked above it, and only the judgment's own ruling named |
| A185 | A block matched at its pin only through a ruling the left-out change held | Matched, unmatched bare, though its report was open bare in its own reach |
| A186 | A proof of the later proposal in A180, and of its block | Closed, open bare, the waiver named, the obligation's bare state null. A proof claiming closed bare and unmarked is refused |
| A187 | A charter proposal's `ended/` content names a seat whose making block its reach doesn't hold | An event, and its proof is accepted without that block |
| A188 | A report of a block carries its change with names out of order, as bytes | Not an event, found when bodies are read, in every order of admission |
| A189 | A charter block under a version the checker lacks has a wrong root, no pins or another `prev`; another is right but for the version | Not an event, at a checker lacking the version too; the right one is held |
| A190 | Two forged events, the lower citing only a charter block a checker lacking a version holds | A full checker names the lower, a lacking one the higher, each in every order |
| A191 | An anchor, a base entry, or an id the question names, a status's block id and a seat's block included, that isn't a digest | Malformed |
| A192 | A charter verdict signed before any charter change, its `at` the ledger id | Accepted, nothing missing |
| A193 | A share and a seat whose capabilities aren't listed in sorted order, asked their standing | Their capabilities as listed; a proof listing them sorted is refused |
| A194 | A proof with no base carries an event the checker holds, with a bad signature, then with its own | Refused, then accepted; the copy the checker holds is the one it kept |
| A195 | An act on the charter asked of a checker lacking the version in force | Not permitted, no judgment; held by the lacking checker |
| A196 | A proposal on another commons sets an `ended/` name to content shaped like an ended entry naming an event | Content: no reference, and that event isn't in its proof |
| A197 | A verdict whose signer is the only approver; its truth asked | True, its judged decision open with that approval counted, nobody apart, its certificate empty |
| A198 | A charter change lowering `rule/main` lands only through a waiver of the charter's review, or a set-aside of its fail; then a proposal under the lower rule | The change isn't in force bare. The proposal is open, closed bare, marked by the ruling. Through a pass instead, in force bare and nothing marked |
| A199 | A waiver lands p1, so its standing obligation binds p2 only with rulings; a second waiver waives it for p2, and a set-aside makes p2's decision differ | The obligation is waived, none bare, and its mark names both waivers; the decision's mark names the second waiver |
| A200 | A set-aside sinks p's block, which is matched bare; a later block lands only through a waiver of its own standing obligation | With rulings, p stands and is closed; bare it landed by its report and keeps that judgment, without the later block's obligation |
| A201 | A seat set only through a waiver approves a proposal that needs two voices | Its approval is full with rulings and counts for nothing bare. Open, closed bare, marked by the waiver |
| A202 | A seat removed only through a waiver approves afterwards; elsewhere, a removal in force bare follows a change that isn't, its evidence reading only what both lines share | Its approval isn't full with rulings and is bare, the seat being live bare. Closed, open bare, marked by the waiver. The later removal is in force bare, and the seat gone bare too |
| A203 | A charter change built on one in force only through a waiver | Its change doesn't apply bare: it is closed bare, not in force bare, and the first waiver marks it and every decision after |
| A204 | A set-aside of a pass and a set-aside of a veto on one landing cancel in its status, which is unmatched both ways; a later proposal its standing obligation would bind. Then a set-aside sinks a block reported under a seat set only through a waiver | The later decision is marked, naming the set-aside that kept the obligation off. In the second, it names that set-aside and the waiver, found against the line as it is |
| A205 | A verdict under a rule that a charter block set only through a waiver | Current with rulings; bare it was judged by what the waiver changed, so whether it counts is unknown: open, unknown bare, marked by the waiver |
| A206 | A kernel version set only through a waiver, and a verdict under it | Version 2 in force, 1 bare. The verdict counts with rulings, is unknown bare, and the waiver marks the decision |
| A207 | A charter change of version, in force only through a waiver, leaves a certified landing out; then the pin. Another such change holds a veto of the landing | Unmatched, judged again under version 2; bare the change changed nothing, so matched bare, the waiver in the block's marks. The veto it held counts with rulings and not bare |
| A208 | A proof of the decision whose landing A185's block shows matched only through a set-aside the left-out change held | Landed and final with rulings, never carried out bare, the set-aside named. A proof claiming it landed both ways is refused |
| A209 | A proof of A200's decision | Where it stands with rulings; landed bare by its report, with that report's judgment; the set-aside named |
| A210 | Proofs of a decision and of a level on a line holding A198's charter change; of the level and standing of an approval by a seat set only through a waiver | Every answer names the waiver in its line's marks; the decision is open, closed bare, marked by it. Without the line's marks, refused. The approval is full, none bare; the seat stands only with rulings |
| A211 | A proof under A206's version | Names version 2 and version 1 bare. Held at admission by a checker lacking 1, at the answer by one lacking 2 |
| A212 | An event under a seat whose charter block nothing in the proof holds; another with the block in its reach | Missing: the seat is one digest that resolves to nothing. The other is an event, its proof holding the block |
| A213 | A report whose outside id is a forty-digit git hash | An event, and matched: an outside id isn't an id |
| A214 | A charter block holding an `ended/` entry, right but for a version the checker lacks | Held, in every order of admission; accepted by a full checker |
| A215 | A charter change lands only through a waiver of the charter's review; then honest changes, each reviewed on the whole charter as it stands, one of them lowering `rule/main`; then a proposal under that rule | The first isn't in force bare. Each later review read what the waiver let in, so it is unknown bare, and so is the first later change's decision: it is unknown in force bare, and the bare line is unknown from it. The proposal is open, unknown bare, marked by the waiver. (Draft 9 had the later changes in force bare, their reviews moved onto the bare charter) |
| A216 | The same under a certified `rule/charter`, its later changes certified by verdicts naming, as they must, the last change with rulings | Each verdict names a block not in force bare, so it is unknown bare. Every later change is unknown in force bare; a proposal under the rule one set is open, unknown bare, marked by the waiver |
| A217 | A waiver lowers `rule/charter` from two approvals to one; then a change with one approval, and one with two | The first isn't in force bare, whatever its review would have said: closed bare, marked by the waiver. The second's review read the lowered charter: unknown in force bare. Judging the decision on the line as it is would have let the first land bare |
| A218 | A block passed by the walk with rulings, matched bare, its first report under version 2; a first report that is one only bare, under 2; and a walk with rulings that stops below a block the bare walk needs, under 2, with a landing above it in whose own reach a dropped report sinks that block | A checker lacking 2 holds each, the honest proofs and forged ones; it never refuses an honest one |
| A219 | An act by a seat set only through a waiver, and by one removed only through a waiver | Permitted with rulings and not bare, and the reverse; the line's marks name the waiver; a proof claiming the first permitted bare is refused |
| A220 | A set-aside and a waiver on one landing, its block unmatched both ways; a later proposal either alone would close | The later decision is open both ways and unmarked, and so is the block |
| A221 | A charter change landed only through a waiver, its decision asked | Landed with rulings; bare, judged where it stands both ways, its change already applied with rulings, so the review binds bare only |
| A222 | A charter block after one not in force bare, made by a seat whose chain has branched | Valid, its level closing; in force bare, since bare tests its maker as admission does |
| A223 | A main proposal landed only through a set-aside, then a charter change only through a waiver | The decision names the set-aside and the waiver: the line's marks join on every commons, though the landing came first. The block's marks name only the set-aside |
| A224 | A block below whose proposal lists only a non-standing obligation that a later proposal lists too, waived there; the later decision marked for another reason | Its mark doesn't name that waiver: the blocks below are read by region |
| A225 | A charter proposal whose `ended/` content names a seat whose block it doesn't reach; as a delta against that block | Accepted both ways: the seat is a value, resolved only from the proposal's own reach |
| A226 | A verdict that signed `closed`, its judged decision open bare in its own reach, and the block it lets match bare | Counts bare; the block is unmatched, matched bare. The inert world says otherwise, so the oracle doesn't compare a world with verdicts |
| A227 | A commons and its rule that only a waiver added; a landing on it; a later honest charter change, its review narrowed to what it changes | No chain bare and no pin of it there; a proposal on it is open, closed bare, marked by the waiver; the later change is in force bare |
| A228 | A215 with the later reviews narrowed to the names each change makes; and a waiver that changes an entry's content, then a review reading only which names that range holds, then one reading its entries | Those reviews read nothing the waiver changed, so they are known; the changes are in force bare, and the proposal is open both ways, unmarked. The names-only review is known; the other is unknown |
| A229 | A waiver lands `y`; an honest narrowed fail reads `y`'s range on a proposal that never lands; an honest change removes `y`; another lowers `rule/main`; a proposal under it | The removal doesn't apply bare. The fail is unknown bare, so the later change is unknown in force bare, and the proposal is open, unknown bare, marked by the waiver. Draft 9 moved the fail onto a charter without `y`, where it refuted every later change: closed bare, which was false |
| A230 | The mirror: a waiver removes `z`; a narrowed fail says `z` must be there; an honest change puts it back; then a change of `rule/main` | The same: unknown bare, marked by the waiver |
| A231 | A229 with no grant to narrow: one fail, judged by everything, on a charter that held `y` | Unknown bare, never re-based onto the bare charter to refute a later change |
| A232 | A floor makes every charter review cover `y`; a waiver lands `y`; a narrowed pass reads `y`; a waiver removes `y`; a later change nobody reviewed | Closed with rulings, unknown bare, marked by both waivers. Draft 9 moved the pass onto the bare charter and showed the change open bare, though nobody reviewed it |
| A233 | A232's change then lands only through a waiver of its own review | Unknown in force bare, so its waiver joins the line's marks, and every decision under the rule it lowered names it. Draft 9 had it in force bare and named it nowhere |
| A234 | A waiver lands a note; a main landing whose evidence read the charter after it; a later proposal in its standing obligation's region; another proposal for the same change that never saw the landing | The landing's bare status is unknown; its standing obligation binds the later proposal unknown bare; both decisions are unknown bare, marked by the waiver, the landed one's bare side unknown whole. Whether the other was carried out bare is unknown, so it is closed, unknown bare |
| A235 | After A234's waiver, `any[by(s0, approve), all[count(approve, 1), met]]` on main, an obligation's state unknown bare; with and without s0's approval. And `all[met, count(approve, 2)]` with one approval | With it, open both ways and unmarked: Kleene's rules decide where what is known decides. Without, unknown bare, marked. The last is closed both ways, unmarked, though `met` comes first |
| A236 | A waiver sets a seat; it reports a main block; evidence made on that block | Bare that block isn't one, so the evidence is unknown bare, and so is the decision it bears on, marked by the waiver |
| A237 | Verdicts on main before and after a waiver that landed only a note, under a rule the note didn't change | Both known: they count bare, and the decision is open both ways, unmarked |
| A238 | A verdict whose judged decision is unknown bare in its own reach; under `certified(1, ...)` and under `certified(2, ...)` | With one needed: unknown bare, marked. With two: closed both ways, unmarked, since it falls short however it would count |
| A239 | A change after a waiver, its review reading what the waiver let in | Unknown in force bare; on that line the decision, the version and whether an act is permitted are unknown bare |
| A240 | A kernel lacking version 2 meets, on the walk, a held block naming the proposal below a matched one naming it too | It judges none; a full kernel has it landed by the lower block. Passing over the held block would land it higher |
| A241 | A proof of a decision on a line unknown bare from a change after a waiver | Open, its bare result null, its obligation's bare state 5, unknown, the version bare null, the waiver in its mark and the line's marks. Claiming the bare result or the version known is refused |
| A242 | Proofs of a level, a standing and an act on that line | Each bare value is null, and the line's marks name the waiver |
| A243 | A status final before the line became unknown, proved from its pin and from a later event; and a decision it landed | Its bare status is the same from both: known, as fixed at its pin. The landing's bare side is known too |
| A244 | A landing after the line became unknown | Landed with rulings; its bare side null, its block's bare status null, the waiver named |
| A245 | A certified landing whose report a later honest change leaves out; the change holds a fail that read what an earlier waiver let in; then the pin | Unmatched with rulings, judged again with the fail; bare the re-judgment is unknown, and so is the block's bare status, never unmatched |
| A246 | Under a certified `rule/charter`, a verdict signed on genesis; then a waiver lands a note | Stale with rulings; bare it counts, since the bare line's last change is still genesis: closed, open bare, marked by the waiver |
| A247 | A waiver lands a note; an unpinned fail on main whose `at` names that charter head, judged by nothing of the charter; a contradicted pass naming it; and an unpinned fail naming, at genesis, a commons only a waiver added | The first two are known, read on the bare line: made on the proposal's bare version, the same both ways, unmarked. The third is unknown bare, marked by the waiver; one naming a commons that exists neither way is known |
| A248 | After an unrelated charter waiver, a set-aside of an honest fail on main; anyone files evidence on another proposal narrowed to an entry this one lacks and to what the waiver let in; or a pass narrowed only to that; or a pass left closing by its share's revocation | The first can't bear here: open, closed bare, marked by the set-aside. The second bears, but a fail is current bare: the state unknown, known not met, so closed bare. The third could have said fail, and as one it would count: unknown bare |
| A249 | A pass on a charter proposal whose change doesn't apply to the bare charter, narrowed to a name no ruling touched, carried to another proposal | Unknown bare, since bare it names no version; the other proposal is open, unknown bare, marked by the waiver |
| A250 | A landing whose bare status is unknown; a proposal for the same change made after it saw that landing reported | Not carried out by it either way, so open both ways, unmarked: the carried-out test is read first |
| A251 | On a line unknown bare, a waiver of a proposal's obligation that matches its landing, which carries in a standing obligation; the next proposal in its region | That obligation's state there names the waiver, found against the line as it is, where the report is valid though its own reach's bare line is unknown |
| A252 | After a waiver, a checkpoint reaches a fail whose share is revoked later; another fail's share is revoked before the checkpoint | The first stays closing bare, as with rulings, and refutes both ways; the second counts nowhere either way |
| A253 | A landing matched only through a set-aside; after it, an obligation on the proposal and a set-aside of its pass | Landed with rulings, open bare where it stands; the decision names both set-asides, the second only through the side judged where it stands |
| A254 | A seat only a waiver set reports a main block, an honest orderer one on top; a judge signs open onto the top | The verdict is unknown bare, never known not to count by a judged decision that has no version bare: open, unknown bare, marked by the waiver |
| A255 | Only rule changes certified; a waiver lands a note; an honest change in force bare; a certified change of `rule/main` whose verdict names that block | That block holds another charter bare, so the verdict is unknown, and the change it certifies is open, unknown bare |
| A256 | A kernel lacking version 2; a block whose first report it can judge is unmatched only through a closing set-aside, the other under version 2 | Unmatched with rulings, held bare: the bare walk meets it, so it judges none |
| A257 | A seat only a waiver set fails a landing's obligation; a set-aside of that fail held by a left-out change; the pin; a later proposal reading the block, marked by a waiver | The pin's re-judgment bare names nothing, with the line as it is it names the set-aside, and the later decision names it |
| A258 | A proof of a decision that landed nowhere, on a line unknown bare; a status from before the line became unknown | Its bare side and bare certificate are null; a known line's rule with no certified term gives an empty certificate; a bare side judged where it stands is refused |
| A259 | After an unrelated charter waiver, a main proposal met by a pass made on it and by one carried from another; a fail on a third proposal, narrowed to an entry it lacks and to what the waiver let in, that could only silence the carried pass; then the same without the pass made on it; then two such fails, each able to silence one of two carried passes | The first is known: met and open both ways, unmarked. The second and third are unknown bare, marked by the waiver: silencing changes the state, and the two fails are weighed together |
| A260 | The same fail from a voice whose only sponsor is the author, whom the obligation sets apart | As a fail it could never count, so it silences nothing: open both ways, unmarked |
| A261 | A seat only a waiver set and a genesis seat report the same main block concurrently; evidence names the first report; then a rival halts the chain below that block | The block is one bare by its other report, so the evidence is known: open both ways, unmarked; off the chain too |
| A262 | A seat only a waiver set reports a main block and an honest orderer one on top; an honest charter change in force bare pins the top block; evidence names it | No report of it is valid bare, but it is on the bare chain, so the evidence is known, as a verdict naming it is: open both ways, unmarked |
| A263 | After a waiver lands a note, an honest review of a charter proposal judged by everything | The proposed version is in doubt, so the review bears: open, unknown bare, marked by the waiver |
| A264 | A verdict onto a block the bare chain doesn't hold, under `any[met, certified(1, ...)]`; a set-aside of a fail by a seat only a waiver set | Open, unknown bare: with the line as it is the verdict counts, so that judgment names nothing; the decision names the waiver, and the set-aside only as the verdict's own judged decision does (A268) |
| A265 | Under `certified(2, ...)`, two verdicts unknown bare, one from a seat admitted after the proposal | That one is known not to count: closed both ways, unmarked |
| A266 | A proof of the truth of a verdict onto a block the bare chain doesn't hold | True; its judged decision open with rulings and null bare, every bare state 5, the waiver in its mark. Claiming it known bare is refused |
| A267 | A seat only a waiver set fails a proposal, contradicting a pass on it that carries to a main proposal it doesn't; both the pass and the fail are set aside | Closed, open bare: with the line as it is the two set-asides together change nothing, but on the bare line, put back, they close what is open bare, so each is named beside the waiver |
| A268 | Under `certified(1, met)`, a set-aside of the only pass; a judge signs `closed`, truthfully; a later pass; then landed; then the same after a waiver landed a note, with a waived fail that read it; then with a change reviewed by everything after the waiver | Closed, open bare, marked by the set-aside, which the verdict's own judged decision names; the block unmatched, matched bare, its marks the set-aside. With the line unknown in the verdict's own reach or in R, its currency is unknown, and the set-aside is still named |
| A269 | After a waiver, a fail judged by everything on a junk charter proposal that adds a note; an honest change adding another, its review narrowed to it; landed; the same on main, a fail on a proposal setting `f` based on a block bare isn't one; a pass carried here, narrowed to a range holding `f` | The fail's proposed version still holds what its change sets, which these versions lack, so it bears on none and silences nothing: known, open both ways, unmarked; the change is in force bare, and the line stays known |
| A270 | Evidence names a report under a seat only a waiver set; a genesis seat reports the same block, after the evidence | That report is outside the evidence's own reach, so the block isn't one bare there: unknown, open, unknown bare, marked by the waiver |
| A271 | A proof of A268's landing: its status and its decision | Unmatched, matched bare, the block's marks the set-aside; the decision where it stands with rulings, landed bare, naming it |
| A272 | A267 on a standing obligation that binds the main proposal bare only through a block below of unknown bare status; then the same with a set-aside of a fail that carries nowhere, beside a pass made on the proposal | Closed, unknown bare, each set-aside named beside the waiver: as if it binds, its state differs with them put back. In the second, open, unknown bare, the waiver alone: put back, that set-aside changes nothing |
| A273 | A267 with the pass's set-aside made by the seat only the waiver set; the same with the silencing fail unknown bare, having read the charter a waiver changed; a set-aside of a fail unknown bare that bears, beside a known fail and pass | Put back as each applies with rulings: closed, open bare, both set-asides named. With the fail unknown, unknown bare, both named: put back, its set-aside makes nothing unknown. In the third, unknown and known not met bare, disputed put back: the state names the set-aside beside the waiver, the line's mark, the decision closed both ways |
| A274 | After a waiver, a fail judged by everything on a charter proposal; an honest change lands, in force bare, and the fail is stale with rulings; an honest review of the proposal narrowed to its change; the same on main, a fail on another proposal narrowed to `a` and the whole charter, against a proposal whose pass read the later charter | Kept: the fail's charter in doubt matches the later one, so it bears: open, unknown bare, marked by the waiver, and the five worlds disagree |
| A275 | Under `certified(1, met)`, a set-aside of the only pass; a judge signs `open`, false with rulings; then with a later pass, landed; then on an unknown line; and a judge who signs `closed` onto a decision open both ways | Its judged decision is open bare in its own reach and nobody can say what it would have signed: unknown currency, closed, unknown bare, marked by the set-aside through the verdict; the block unmatched, of unknown bare status, its marks the set-aside; named on the unknown line too. The last is false both ways: closed both ways, unmarked |
| A276 | A fail from a voice ended only through a ruling and a pass, both narrowed to what no ruling touched, on a charter proposal; a fail known bare beside unknown evidence that bears | Disputed bare, code 3, in the decision's proof; known not met, code 5 |
| A277 | After a waiver, a fail by one `names` slice on a charter proposal adding `note3`; a proposal adding `note4`, then one adding `note3` with other content | Its proposed version holds `note3`: it bears on no version lacking it, so open both ways, unmarked; by names it matches the second, so unknown bare, marked by the waiver |
| A278 | Under `certified(1, any[by(s0, approve), met])`, a pass and a fail, the fail set aside; a judge signs `open`, truthfully; a later fail, and `s0` approves | Disputed both ways, so no state is marked; the verdict counts with rulings only: open, closed bare, the set-aside named through its own judged decision alone |
| A279 | Under `certified(1, met)`, a waiver lands `rule/main` = `met`; a pass, and a judge signs `open` with the rule genesis has; landed; the same where the waiver landed `certified(2, met)`; a waiver lands `kernel` 2 and the judge signs version 1, or 3; the first with a set-aside of the pass before the verdict and a later pass | False with rulings by its rule only, and bare its rule is its own reach's: unknown currency, open, unknown bare, marked by the waiver; landed, matched, of unknown bare status. With `certified(2, met)`, and with version 1, closed, unknown bare. Version 3 neither charter has: known not to count, closed both ways, unmarked. With the set-aside, it brings its own judged decision's marks: the set-aside named beside the waiver |
| A280 | Under `any[certified(1, met), all[count(approve, 2), met]]`, a note lands through a waiver; a judge signs an honest change `open`, naming genesis; the same after an honest change in force both ways | Genesis is the bare line's last change: false with rulings by its block only, unknown currency, closed, unknown bare, marked by the waiver. After the honest change, false both ways: closed both ways, unmarked |
| A281 | `any[by(s0, approve), met]` at genesis, a waiver lands `certified(1, ...)` of it; a pass and a fail on p, each set aside; a judge signs `closed`, or `open`; a later pass and fail, and `s0` approves. Then: a waiver lands a seat `s9` and `certified(1, met)` over `count(approve, 1)`; `s9`'s pass, set aside; a judge signs `open`; `s0` approves; then a second pass by `s9`, set aside after the verdict | The judged decision in its own reach is closed both ways, but its state differs: closed, open bare, both set-asides named through it beside the waiver. In the second, its own reach is closed with rulings and bare and open with the line as it is: the set-aside named through that judgment. The later set-aside changes no result, and where marks are found the verdict counts for nothing: named nowhere |
| A282 | Under `any[met, none(veto)]`, a charter change to `rule/main` with a review pass and a veto, each set aside, lands; a main proposal with its own waiver | The charter block is in force bare and its judgment unmarked; the main decision, open, closed bare, names both set-asides beside the waiver |
| A283 | A standing obligation binds bare only, its block matched only bare; after a waiver, evidence unknown bare on it bears on a later proposal, which waives it; and without the waiver | Put back the waiver waives whatever the evidence: unknown bare, the state named by the waiver beside the set-aside and the charter's waiver; without it, those two alone |
| A284 | A273's third world with the set-aside on a second known fail, then on the unknown fail | Put back, unknown and known not met as bare: the set-aside named nowhere, the state marked by the waiver alone. On the unknown fail: disputed put back, named |
| A285 | A standing obligation binds bare only, its block unmatched only through a set-aside of its pass, on a line that doesn't differ bare; a later proposal waives it; and without the waiver | Open, closed bare, unmet bare: put back, the waiver waives, named beside the set-aside; without it, the set-aside alone |
| A286 | A275's set-aside of the only pass; a judge signs `open` under a rule, version or block that neither charter has; the first on A275's unknown line, with a later pass | Known not to count: closed both ways, unmarked. On the unknown line, the verdict false both ways brings no marks: the set-aside named nowhere |
| A288 | After a waiver lands a note, under `any[certified(1, met), all[by(s1, approve), met]]`, A285's obligation binds bare only; a later proposal's waiver of it by a share; a judge signs `open`; the share is revoked. Then, under `none(veto)`, a set-aside of a fail by a share, a judge signs, a veto set aside, the share revoked | The waiver, full in the verdict's own reach and closing in R, is named through it, put back there: open, closed bare. Under a rule with no `certified` term no verdict brings its marks: only the veto's set-aside named |
| A289 | Under `any[met, none(veto)]`, a vetoed note lands through a waiver; a main proposal with a pass and a fail that read the note, the fail set aside, lands; then A282's charter change | Matched, of unknown bare status; the landed decision, closed, unknown bare, names the later charter block's two set-asides beside the waiver and the fail's set-aside |
| A287 | A279's first world as proofs | The decision open, null bare, marked by the waiver; landed, matched, its bare status null; claiming it known unmatched bare is refused |
| A290 | Main rule `met`; p carries its own O, waived. On T a pass on p set aside; a pass on another proposal narrowed to `a` carries to p, and a fail on a third, narrowed to `c`, silences it, set aside too. Then: a set-aside below that changes nothing in a block p reads (and A182's and A253's second worlds, A204's veto set-aside); a proposal carried out bare only, by a report valid bare only, a share's waiver in its reach revoked; an obligation needing two voices that binds bare only, its one pass set aside | T met both ways and unmarked; open, closed bare, the decision naming the waiver and both set-asides. Below, the set-aside named beside the waiver; bare only, the share's waiver named beside the line's; the last, the set-aside named beside the block's |
| A291 | Under `certified(1, met)` a pass, set aside; a judge signs `closed` truly, then `open`, of unknown currency; as a proof | Closed, open bare, marked by the set-aside; the bare certificate null, not the first verdict; claiming it is refused |
| A292 | Genesis has `rule/side` and no `commons/side`; a waiver lands it; p on side, with and without an obligation met by a pass, lands at height 1; as a status proof | Bare the landing has no version: its judgment open, closed bare, marked by the waiver; matched, unmatched bare, its marks the waiver; the old answer is refused |
| A293 | A waiver lands R1; a judge signs R0, the rule bare has, `open` onto its own reach closed both ways, or `closed` onto it open both ways | Read no further: unknown currency either way, closed, unknown bare, marked by the waiver |
| A294 | A commons only a waiver added; a verdict at its genesis under the null rule, its own reach opened by a share's set-aside of a fail, revoked; then a set-aside, a pass and an honest verdict | Genesis is on no bare chain where the commons isn't pinned: false both ways, it brings no marks; open, closed bare, the share's set-aside named nowhere |
| A295 | On an unknown line, a verdict false with rulings by its rule, its own reach opened by a share's set-aside of a fail, revoked; a later pass and verdict | Its bare test is unknown, so it brings its marks: closed, unknown bare, the set-aside named |
| A296 | A waiver takes order from s1; s1's block is on the bare chain only; a judge signs `open`, or `closed`, onto it | False with rulings by its block, unknown currency: closed, unknown bare, marked by the waiver |
| A297 | On an unknown line, a true verdict, its own reach opened by a share's set-aside of a fail; an honest change to a rule with no `certified` term; the share revoked | The gate stands open by the unknown line: closed, unknown bare, the set-aside named. Since P251 the proposal's span keeps the earlier `certified` rule, which opens the gate too; a second form makes the proposal after the change, so that only the unknown line opens it: the same values |
| A298 | A block below, its report closed every way, beside a verdict false by its rule, the bare one, and one false only by its result, whose own reach holds a share's waiver, revoked; a later proposal it binds, waived | Neither verdict counts where marks are found, but the report's closure holds them: open, closed bare, the share's waiver named (P152) |
| A299 | A block below whose report is open with rulings and bare, closed with the line as it is, under a rule landed with a seat s9; a verdict false by its rule, the bare one, or one true but for its result under a rule whose `certified` term is the bare one's only, a share's waiver in its own reach | Where marks are found it brings nothing, but the report's closure holds it: open, closed bare, the share's waiver named (P152). With a later proposal bound by it, its pass set aside: its state takes the block's marks with the line as it is, which don't name the waiver |
| A300 | A281's own reach, under `certified(1, any[by(s0, approve), met])` landed by a waiver: a pass set aside, a fail set aside by a share, and one of two fails on another obligation set aside by it too; a judge signs; the share revoked; a later pass, fail and `s0`'s approval | Closed, open bare; both share's set-asides, which apply in the verdict's own reach and not in R, named through it, by its judged decision's state and own rulings, beside the waiver and the first set-aside |
| A301 | A verdict on p whose judged decision is the same with rulings and bare in its own reach, and differs with the line as it is, reading A299's block below; in R a later fail by s9 | Closed, open bare, the same both ways where marks are found in R; the share's waiver named through the verdict's judged decision where marks are found alone |
| A302 | A waiver lands seat s5; a charter proposal setting `rule/main` from `by(s0, approve)` to `met`, A290's two set-asides on its review; s5 lands it, open both ways and not in force bare; p on main; as decision and level proofs | p open, closed bare, naming both set-asides and the waiver; the line's marks name all three; draft 12's answer, the waiver alone, is refused |
| A303 | A290's two set-asides on q1's own obligation, its block unmatched both ways; q2 on it, its block matched; p bound by q2's standing obligation, its pass set aside | p closed, open bare, naming both set-asides through q2's block's closure, beside its own |
| A304 | Under `any[certified(1, met), all[by(s0, approve), met]]`, A290's two set-asides in the own reach of a verdict on q, one by a share, revoked or not; q landed, matched both ways; p bound by q's standing obligation, its pass set aside | p closed, open bare, naming both through q's report's closure |
| A305 | Under `all[certified(1, count(approve, 1)), met]` on the charter, A290's two set-asides in the own reach of a verdict on a charter proposal setting `rule/main` to `met`, one by a share, revoked or not; its block in force bare; p with its own waiver | p open, closed bare, naming both through the line's closure, beside the waiver |
| A306 | A waiver lands `certified(1, met)` over bare `met`, a judge signs open on p; or lands `met` over `certified(1, met)`, the judge signing before; as decision proofs | The bare certificate over the bare rule's terms: empty and known, or the verdict; read off the other rule, refused |
| A307 | A pass and a fail on q, the fail set aside, q landed; p with its own waiver; then a fail on p made on genesis, set aside | p open, closed bare, marked by the waiver alone, the set-aside on q no own ruling of p; the second set-aside, of evidence on p, named. Then, bare, a set-aside of a fail unknown bare that could silence a carried pass only through its version in doubt: no own ruling with rulings, named put back |
| A308 | A waiver lands seat s5; a charter proposal, reviewed, a share's set-aside of a fail on it that counts for nothing; s5 lands it, not in force bare; the share revoked or not | Closed, open bare where it stands, marked by the waiver and the set-aside, an own ruling of its landing's judgment alone. Then a verdict on it, the share revoked: its judged decision names the set-aside, read at the landing (Q108) |
| A309 | A charter proposal adds note y, landed through a waiver; an honest change removes y and sets a certified charter rule; a share's set-aside of the approval; a verdict on it; the share revoked; a pass at genesis | Closed, open bare where it stands, marked by the waiver and the set-aside of a ruling on it |
| A310 | A299's shape under a pin: a block whose pin's re-judgment differs only with the line as it is, its mark there a waiver on the report's proposal; p bound by its standing obligation, its pass set aside, or with its own waiver | With p's own waiver, open, closed bare; with the pass set aside, closed, open bare, p's state of the standing obligation taking the block's marks with the line as it is, the report's waiver among them. And a verdict and a share's set-aside that only the re-judgment on chains the pin settles reads: the set-aside named through it |
| A311 | Main rule `all[by(s0, approve), met]`; a waiver lands `all[certified(1, met), met]`; on p a share's waiver of T, a judge signs `open`, the share revoked, a fresh pass meets T; a second waiver lands `met` | Since P251 (P255): the earlier rule stays on p's span, and the verdict, signed before the second waiver, counts for nothing after it: closed with rulings as bare, unmarked. Left out alone, the second line ruling opens p (A220); the share's waiver alone changes nothing. Made after the second waiver, p shows P156's pair again: verdicts A662 |
| A312 | Under `all[certified(1, met), met]` a pass meets T, a share's waiver of T changes nothing, a judge signs `open`, the share revoked; a waiver removes seat s4, which then reports p's block, valid only bare; and the same with a later honest change to `met` | Open, closed bare, landed bare: the judgment names the share's waiver through its bare landing's closure, beside the removal's waiver; the judged decision names only the removal's (P157). With the later change, since P251 (P255): the certified rule stays on p's span and the verdict counts for nothing past the change, so closed both ways and unmarked; the judged decision is as before |
| A313 | p with its own waiver; an honest charter change, a review pass set aside beside another; a fifth seat's checkpoint on genesis that doesn't see it; a checkpoint on it after | Past the change, open, closed bare, naming the set-aside through the line's closure beside the waiver; on the rival leaf, the waiver alone (P157) |
| A314 | q on acts, with its own waiver, judged at main's height 2 open and marked by it, acts having a block at height 1; s0 reports main's block at height 2 naming q; then the report leaving out a charter block that makes main's rule certified, and a checkpoint pinning it; then under kernel version 2, offered to a kernel that implements only 1; and judging's world, without verdicts | Unmatched, not `uncertified`, bare too; no judgment made, in its own reach or at its pin; no marks and no closure; never held, so its block is unmatched both ways where it was held; q carried out by nothing (P158) |
| A315 | An honest report in a proof, its `ledger` field changed to bytes that aren't a digest, or to a digest of another ledger, each signed again by its key | Not an event, named, at step 3; other-ledger at step 4 (P159) |
| A316 | Solo: one seat, `by(me, approve)` on the charter and main | Every decision's fewest is 1, needs and alone are that seat; nine charter cells after merging, four null by name; the four sentences all said ([strength](strength.md) §8) |
| A317 | A council: three of four approve everything, and `changes("seat/", "seat0", none(veto, subjects))` | Fewest 3, nobody needed; only s1 vetoes a change of `seat/s1`, its terms a count of 3 and a none of 0 |
| A318 | Open door: every seat a root, any one approval changes the charter | One seat can admit unlimited voices and then decide anything, each seat alone; main, which needs two, two |
| A319 | Admission and rotation by one, everything else by two, two roots of three | One change: admission 1, confirmation 2. One seat grows all the same: it rotates s1, a root, into a key it holds, and then confirms (P173) |
| A320 | Main needs two approvals and `none(approve, s1)`, and no seat can set rulings aside | s1's approval would close it, so it counts for nothing: fewest 2, s0 and s2 both needed, s1 the veto (P165) |
| A321 | Unanimous `share-of` over three seats, one of which never signed, vouched by the other two; and two thirds of two seats | Fewest 3; that founder named, needed, and the voices that signed can't carry it out (P169). Two thirds of two: its floor 2, rounded up, and fewest 2 |
| A322 | One root; s0 admits n0; main counts one approval with the author and its sponsors apart | Only s1 can propose so that someone counts; n0 counts through s0, which lends its path without acting: fewest 2, needs s1 alone |
| A323 | `certified(2, met)` on main, s0 the only orderer and a judge | Fewest 3: s0 makes the block and is apart, so two others judge; all three needed; its judges every seat that may sign (P170) |
| A324 | An obligation of at-least 3 with one root, only s0 holding `rule/waive` | Its term is 1, by the waiver; s0 alone waives it and is needed |
| A325 | Main reads `met`; s0 holds `oblige`; s1 can neither oblige, propose nor waive | s0 can stall main, and the commons' stall is 1; nobody stalls the charter (P174, P185) |
| A326 | Main needs two of {s0, s1} and two of {s2, s3} | The floor is 2 and the fewest 4: with a limit of 1 set, `[2, 4]`; of 6, `[3, 4]`; of 10 or more, exact (P164) |
| A327 | Main's rule names a seat that isn't there | Never: fewest null, its term null, nobody needed; the charter has a breakpoint at `seat/gone`, which one approval admits, merged in the report with its equal neighbors (P172) |
| A328 | A sealed charter | Every charter cell null but those under `ended/`; nobody grows; "The charter is sealed: of its entries, only endings of keys can change." |
| A329 | `rule/` names need all four; every other name one | `rule/` cells need four, notes and admissions one; but one seat rotates the other three into its keys: "One seat alone can amend every clause" (P173) |
| A330 | Main counts one approval from s2 or s3; only s0 is a root; then s0 vouches for s2 | Two, s0 and s2, since a coalition's own vouch is one of its moves; with the vouch on the record, one (P170) |
| A331 | Only s0 holds `order`, and any one approval decides | Every decision's fewest is 1, and only s0 alone carries it out and is needed: "If this voice's key is lost, nothing can change" |
| A332 | Anyone alone admits and confirms; live seats rotate, and every other charter name changes, only with both the owner and s1 | One seat can admit unlimited voices, either alone; taking the charter takes both (P166, P173) |
| A333 | s1's seat rotated to a new key | One voice, named by the seat that began it; counts and votes unchanged |
| A334 | A proof asking question 7, then the same with a report that leaves out a voice that never signed, with `[7, x]`, and at genesis alone | Accepted with the report computed again; `differs`; `malformed`; accepted (P167) |
| A335 | The proof of A334 given to a checker that implements no version of the ledger, and to one that implements its version | Held, naming version 1: the report is computed under the version in force; accepted by the second (P176) |
| A336 | Main holds by c alone, or by a and b together, with a limit of 1 set | `[1, k]`, k what taking voices out in rising order of id leaves, the same at every checker |
| A337 | Only the owner admits; anyone confirms | Only the owner grows, though s1 alone can confirm a seat the owner admitted: "One seat can admit unlimited voices and then decide anything", naming the owner |
| A338 | `certified(1, count(approve, *, 3))` with two seats | Never: a certified term needs its own rule; its terms a certified of 1 and a count that can't hold |
| A339 | An obligation of at-least 2 that nobody may waive | Fewest 2, its term 2, no waivers named |
| A340 | Main needs one approval and `none(approve, *, author)`, with every seat holding `rule/set-aside` and with none | The author's own approval closes nothing: fewest 1, either seat alone, either way; both can veto the other's |
| A341 | `certified(1, met, n/)` with n0 admitted by s0, s0 and s3 orderers, s3 no judge | With s3 the maker, n0 judges alone through s0, which lends its path without acting: fewest 2, s3 and n0 needed (P170) |
| A342 | `none(veto, *, author)` where s0 is the only proposer; a rule that can never hold beside a `none`; and the `none` beside one approval from s0, author apart | s1 is the only veto; a decision nobody can carry out has none, and nobody unsure. And where main counts only s0, author apart, so that only s1's proposals open: s0 is the veto, and s1, spared as their author, is neither a veto nor unsure |
| A343 | `all[count(approve, *, 3), by(s0, approve)]`, and `certified(3, count(approve, *, 1))`, with a limit of 1 set | Floors 3 and 3: the first exact though nothing is searched; the second `[3, 4]`, since the maker, one of the coalition, is apart |
| A344 | An obligation of at-least 3 that only w, a seat that can do nothing else, may waive | Fewest 2: s0 proposes, w waives; both needed |
| A345 | An obligation of at-least 2 and e, a seat that can only give its passes | Fewest 2: s0 and e both needed |
| A346 | An obligation of at-least 3 on main's names from `m`, which nobody may waive | Cells cut at `m`: below it fewest 1, from it never |
| A347 | Only seats named under `n` may approve a `root/` change; s0, the only seat, admits one | s0 alone grows: the seat it admits counts through s0 and confirms itself |
| A348 | s1, the only root, is forbidden to approve admissions, nobody can set rulings aside, and only s1 rotates s1; only seats under `n` approve a `root/` change | s0 can't grow alone: s1 sponsors nothing it was forbidden to approve, so the seat s0 admits counts for nothing |
| A349 | `rule/` names need an approval from under `n`, and a `none` forbids those seats to approve; s0 holds no `rule/set-aside` | s0 grows alone and takes the charter: the roots it admits hold `rule/set-aside` and set their own approvals aside, which then count (P170) |
| A350 | `rule/` names need a unanimous `share-of`, and so does rotating either live seat | One seat grows; taking the charter takes both: unanimity can't be outgrown |
| A351 | A charter obligation on `rule/` names that only s1 and s2 may waive | s0 can't change `rule/charter` alone, but takes the charter alone by growth, since a root it admitted waives |
| A352 | A charter change landed only through a waiver; question 7 asked after it | The answer's envelope, its line, version, version bare and line's marks, is that of any other answer there, and names the waiver |
| A353 | The charter's rule is one approval and `none(approve, *, author)`; two seats | Each seat alone takes the charter by growth: the roots it admits may not approve, but it may, on its own proposal |
| A354 | s0 holds everything, j0 only `verdict`; `rule/` names need `certified(j/, 1)`, and nobody can admit or rotate under `j/` | Taking the charter takes two, s0 and j0, as replayed: a voice only `rule/charter` counts is a candidate (P173) |
| A355 | `seat/` names need `count(approve, subjects, 1)`, three seats | Any seat alone rotates another or admits one, bundling its own seat's rotation, and grows; nobody is needed (P172) |
| A356 | A320's world with every seat holding `rule/set-aside`; and `all[count(approve, *, 1), none(approve, *)]` | Fewest 2 and nobody needed, s1's approval set aside by another; the second, one seat approves and sets its own approval aside (P170) |
| A357 | Roots a, b, w; x vouched by a; w can only vouch; every rule two approvals | Nobody is needed, since w's vouch gives x a second path, so no key is a point of failure; with only a and w as roots and the charter one approval, main, still two, takes three, w among them (P170) |
| A358 | `rule/` names need `by(n0)` or unanimity, n0 vacant; and growth in turn, two a-roots admitting a b-seat that alone changes rules | One seat alone takes the charter each way, by admitting the seat the `by` names, or by growing in turn, as replayed (P173) |
| A359 | Nobody holds `oblige` or `waive`; main's names from `b` read `met` | Either seat alone stalls those names by a standing obligation on its own proposal of `a`; names that read no `met` have no stall; the commons' stall is 1 (P174) |
| A360 | One approval rotates any `s/` seat; everything else needs four | The cell of `rule/charter` needs four, but one seat alone can amend every clause, rotating the other three into its keys, as replayed (P173, P177) |
| A361 | Both rules one approval and `none(veto, *, author)` | Each seat is a veto of the other's changes, and s0 lands one past s1's veto by leaving it out of the reach: a veto binds an honest orderer (P175) |
| A362 | s1 rules alone but can't order; s0 is the only orderer | `rule/charter` takes both, neither alone: "2 seats acting together can amend every clause" (P170) |
| A363 | The `kernel` name needs one approval; everything else two | "One seat alone can change the kernel version", two to take the charter (P176) |
| A364 | s1 signs once, then s0 rotates it to a key that never signs | s1 is a voice that never signed, and main, which needs it, isn't signed (P179) |
| A365 | `rule/` names need a verdict from s2, which holds only `verdict`, and only s2 rotates s2 | Taking the charter takes two (P173) |
| A366 | Only s0 admits and confirms, only s1 rotates s1, and `rule/` names count s0 with sponsors apart | Taking the charter takes two, exactly: a root s0 admitted sets s0 apart as its sponsor (P173) |
| A367 | `rule/` names need two approvals from names in `[x, x` followed by 0`)` | One seat grows, but nobody takes the charter: a cell of one name holds one root (P173) |
| A368 | `rule/` names need `certified(1, count(approve, s0 only, 2))` | Nobody takes the charter: a certified term still needs its own rule after growth |
| A369 | Two holders of `rule` outside both seat ranges of main's two counts | They aren't candidates: with a limit of 6 sets `[3, 4]`, with 10 or 20 exact (P178) |
| A370 | A331's world | Sentence 3 in one wording, "If this voice's key is lost, nothing can change.", naming s0 (P177) |
| A371 | Three seats, the charter's rule two approvals | "2 seats acting together can amend every clause", k in digits (P177) |
| A372 | No seat holds `order`, on a sealed charter, since otherwise genesis can't be adopted; main is `certified(1, count(approve, *, 1))` | Its terms read nobody apart as the maker, `certified` 1 and the count 1; nothing can be carried out (P178, P190) |
| A373 | No seat holds `propose`, on a sealed charter, since otherwise genesis can't be adopted; an obligation of at-least 1 on main | Both seats refute, nobody set apart for an author; nothing can be carried out (P178, P190) |
| A374 | `rule/` names need a unanimous `share-of` over names under `n`, where nobody is live; and main the same over names nobody holds | One seat takes the charter: the roots it admits there fill the electorate and its side alike. Main is never: a `share-of` needs y at least 1 |
| A375 | Main's rule counts the action `waive` | Genesis refuses it, so there is no ledger and no report (formats §7) |
| A376 | a can only propose, order and vouch; b, a root, admitted y and c, which hold only `rule`; main is a unanimous `share-of` over y and c | a and y carry it out without vouching: fewest 2, exact, its floor 1; with a's vouch for y, which frees b's path to c, they can't, as replayed (P171) |
| A377 | `certified(1, count(approve, *, 1))` judged only by s0; s0 and s1 both order | s0 judges and s1 makes the block: fewest 2, both needed |
| A378 | Rotating a seat needs one subject's approval and two others'; s1 can't rule | Three rotate s1, one bundling its own seat, as replayed; the report's readings part there, so `[2, 3]`, with the three unsure, each in fact needed. And a note that needs a subject's approval and another's, subjects apart, with two seats: `[1, 2]`, neither alone, each unsure, since a bundle sets a lone voice's own approval apart (P171, P187) |
| A379 | Nobody may pass, waive or oblige; main reads `met` | Either seat carries out main, and neither can stall it: its own obligation would bind its own proposal, and it can't clear it (P174) |
| A380 | Main needs two approvals and `none(approve, s1)`; only w, which can do nothing else, holds `rule/set-aside` | Fewest 3, all needed: s1 approves and w sets its approval aside (P170) |
| A381 | Only x, a vacant name s0 alone may admit, confirms roots, and `rule/` names count only x; s0 is no root | One seat takes the charter: s0 admits x, x confirms itself, and then counts, as replayed (P173) |
| A382 | Only the seat x can be admitted | s0 admits and confirms x and takes the charter, but never grows: a cell of one name (P173) |
| A383 | `rule/` names need three approvals from names under `n` | One seat grows there and takes the charter with three roots: unlimited is more than two (P173) |
| A384 | Only s0 proposes; `rule/` names count only s0, its sponsors apart | s0 alone takes the charter: a seat it admitted admits another alone, which proposes, setting apart only seats s0 admitted (P173) |
| A385 | X and Y are two seats, X the voice of higher id; only X proposes; `rule/` names count only X, its sponsors apart; an admission needs X's or Y's approval, and nobody rotates Y | The two take the charter, as replayed, the seat they admit sponsored by Y alone. Draft 3's `can` kept X, removing rulers only in rising order of id, so `[2, null]`; draft 4 removes them in falling order too, so `[2, 2]` (P171, P193) |
| A386 | Main holds by s0's approval, or with no approval at all; s1 proposes, nobody sets rulings aside | Only s1 is a veto: s0's approval closes the `none` and carries `by(s0)` |
| A387 | q, a silent root that can only vouch, vouched for s0 and z; only s0 admits under `h/` and confirms; `rule/` names need a unanimous `share-of` over names under `h`, z among them | s0 alone takes the charter by admitting h and never confirming it; confirmed, h is a root of its own and frees q's path for z, as replayed. The same where s0 can't vouch (P180, P181) |
| A388 | A387's world, and the take also needs `by(bb)`, which only x, a seat s0 rotates, may admit | One seat alone can amend every clause, as replayed: admit h, rotate x, x admits bb, then take, never confirming h (P181) |
| A389 | b, the only root, vouched for s0 and s0 for c; nb is admitted only by cy's approval with sponsors apart; `rule/` names need unanimity over c and cy, and `by(nb)` | The vouch nb needs, by a root s0 admitted, stays and frees c's path: s0 alone can't be shown to take the charter, `[1, 2]`, s0 unsure, and sentence 2 isn't said; s0 and c can, as replayed (P181) |
| A390 | The same in six seats: b sponsored k and vouched for c and cy; only a may vouch for cy | {a, cy, k} can't take the charter either way, as replayed; {a, cy, k0} can, k0 a founder nobody sponsored: fewest 3 (P181) |
| A391 | s0 alone may confirm t, a silent voice that vouched for u; `rule/` names need two approvals; and with no roots, t vouched for s0 | s0 and u take the charter, s0 confirming t; with no roots, s0 alone: "One seat alone can amend every clause", as replayed (P182) |
| A392 | Roots a and q; q, which can only vouch, vouched for c; main a unanimous `share-of`; every rule so; and n, a silent root, vouched for a, its only path | a alone carries main out, citing only its own events, as replayed; c isn't needed, and sentence 3 names a alone; a alone takes the charter. In the third, n is no path of its own, since an edge leaves it: a alone carries main out, and `might` holds for a alone (P180, P183) |
| A393 | A363's world on a ledger whose genesis lists one version | The `kernel` cell is null and no sentence says it can change; s0 can't set version 2, as replayed (P184) |
| A394 | s0 holds `oblige`, and no rule of main reads `met`; and a main whose names that read `met` nobody can carry out | Main's stall is null: after s0's obligation, s1 still lands a change, as replayed. In the second it is null too, since a stall would stop nothing (P185) |
| A395 | s0 holds only `oblige`, s1 everything else; main reads `met`; and a world where s0 must pass its own obligation of a kind s1 holds too | s0 is no stall, since s1 waives its obligation and lands, as replayed; s1, whom nobody else can waive against, is. In the second, s0 is unsure, not a stall (P185) |
| A396 | Names `a` to `m` need `count(approve, subjects, 1)`; `seat/` names bind `none(approve, s1 on)` | Only a bundle gives a subject, and every bundle brings in the `none`: s1's approval closes every strategy, the readings part, so s1 is unsure, not stated no veto (P186) |
| A397 | Main is `any(count(approve, *, 1), met)`; s0 can't pass, waive or oblige | s0 stalls main by an obligation it needn't clear, since the count holds without `met`; the commons' stall is 1 (P185) |
| A398 | `rule/` names need three subjects' approvals and s0's, subjects apart; s0 the only seat | One seat alone can amend every clause, bundling the rotations of three seats it admitted in one cell, as replayed (P188) |
| A399 | Rotating a seat needs `certified(subjects, 1, count(approve, *, 1))` | Fewest 2: the seat's own verdict, and another seat to make the block; its judges the seat rotated (P190) |
| A400 | A commons `other` with no rule, and an obligation on it | It decides nothing: never, no terms, no duties, no stall (P190) |
| A401 | An obligation main's rule doesn't read, with a limit of 2 sets; three seats that all may waive under `all(count(approve, *, 2), met)`; and a cell that reads no `met` below one that needs two, with a limit of 1 | `[2, 2]`: a voice that can only waive an unread obligation is no candidate; the stall takes all three, `[3, 3]`; a stall from the cell that reads no `met`, `[1, 1]` (P185, P190) |
| A402 | Two thirds of a to c, and only the author may approve; r1 vouched for a; w can only propose | b is a veto; w, r1 and r2, holding no `rule` or outside the `none`'s `by`, are neither vetoes nor unsure (P186) |
| A403 | u's approval admits under `n/`, and `rule/` names count a seat under `n` with sponsors apart; s0 may approve but not propose | s0 and u take the charter, as replayed: both approve n's admission, so n's path runs through s0 once u is apart. Draft 3's `can` showed no strategy, so `[2, null]`; draft 4's, trying more orders, does, so `[2, 2]` (P189, P193) |
| A404 | Seats below `seat/s0` are admitted by one approval, and `rule/` names count s0 with sponsors apart | s0 alone takes the charter a seat at a time, as replayed: it admits a, a alone admits b, b proposes and s0 approves; `[1, null]`, s0 unsure, and no kernel sentence (P189) |
| A405 | `seat/` names need no approval and `rule/` names one from under `n`; s0 can't vouch, rotate itself or confirm | s0 alone takes the charter, as replayed, by approving an admission whose rule counts nothing, so that the seat it admits has s0 as its sponsor: `can` doesn't rule there, so `[1, null]`, s0 unsure, not never (P189) |
| A406 | `rule/` names need two approvals from a1's cell of two names, and unanimity over h to i; hz is silent, q the only root vouched for s0 and hz before a charter block | One seat alone can amend every clause, as replayed: s0 admits the a1 seats and h, confirms the a1 seats and takes the charter then, since confirming h, or the silent hz, would free q's path for hz (P181) |
| A407 | The charter's rule is `certified(1, unanimity)`; q, a silent root, vouched for c | Taking the charter takes two, a and j: K's judges, like its maker, cite only what they must, so q's vouch is in no reach they make (P194, P197) |
| A408 | x, admitted by s0 and holding nothing, may be rotated by s0; h's admission needs s0's or x's approval; `rule/` names count s0 with author and sponsors apart; and the same where only h confirms roots | s0 alone takes the charter, as replayed: it rotates x, x alone approves h, so h's only sponsor is x, and h proposes while s0 approves; and where only h confirms, s0 alone grows the same way. Both exact (P193, P194) |
| A409 | A408's world with z, a founder holding `rule`, who with s0 may also admit h | The fewest that take the charter is 1, s0 alone, as replayed, and every live voice can too: `might` is monotone in K, so no "never" beside "alone" (P194) |
| A410 | Main is `certified(1, unanimity)`; q, a silent root, vouched for c; a orders, j judges | a and j carry it out, as replayed, each citing only what it must: fewest 2, c not needed, and sentence 3 doesn't name c (P197) |
| A411 | Main is unanimity; q, a silent root, vouched for c, and then a vouched for q | a alone can't: every proposal of a reaches its vouch, which saw q's; a and c can, as replayed: fewest 2, both needed (P197) |
| A412 | No roots; ta, which can only vouch, vouched for hz on the line; `rule/` names need unanimity, `root/` names s0's approval | One seat alone can amend every clause: s0 confirms only itself, not ta, as replayed (P193) |
| A413 | Relays r1 to r3, roots that vouched for z1 to z3; h's admission needs any relay's approval; `rule/` names need unanimity under `z`, sponsors apart | One seat alone can amend every clause: s0 rotates the relays, all three approve h, s0 admits zh, and h proposes, cutting z1 to z3 off, as replayed (P193) |
| A414 | Main is `count(approve, subjects, 1)` | Never, its floor null, nobody unsure: off the charter a change has no subjects (P194) |
| A415 | Main needs one approval and `none(approve, s1, apart subjects)`; nobody can set rulings aside | s0 needed and alone, exact; s1 a veto: off the charter nothing is bundled, so nothing spares s1 (P194, P195) |
| A416 | The charter's rule is A415's main | s1 is neither a veto of a note nor unsure: with s1's approval made, a change that bundles s1's rotation still lands, as replayed (P195) |
| A417 | Main is unanimity over `a` to `d`; q, a silent root, vouched for c, and o, who orders and approves the charter, then landed a charter block that saw it | a alone can't: every block cites the charter line's last block, which reaches q's vouch, though no chain of a's does; a and c can, as replayed: fewest 2, both needed (P197) |
| A600 | The charter tightens `rule/main` from count 1 to count 2, or 9; an orderer whose key hasn't signed since lands its own proposal with its one approval; a checkpoint pins it (round 4's H2) | Matched in its own reach, unmatched at its first pin, on the chain, and the same from every later reach. With two approvals, matched (P250) |
| A601 | A proposal made under count 2 lands with one approval after a change to count 1 | Unmatched: every rule on its span binds. One made after the change lands with one (P251) |
| A602 | A proposal made under count 1, with two or three approvals, lands after changes to 3 and back to 1; or after main's rule is removed and restored | Matched with three only; with the rule removed on its span, never (P251) |
| A603 | A share ending at main's height 1, and a stale report at that height unmatched at its pin | The ending fires all the same: what a block's status is never decides an ending by block |
| A604 | A left-out charter block ends the seat of one of two approvers under count 2 | Matched in its own reach, unmatched at the pin: who may vote is read in the synced set |
| A605 | A stale report and a second report of the same block that read a change to count 3 and a later approval | Matched before the pin, unmatched at it: no report shields another |
| A606 | A stale report whose left-out block is a checkpoint, or a note | The checkpoint judges nothing again; the note judges it again, matched |
| A607 | A block unmatched at its pin | Its proposal is not carried out by it |
| A608 | A stale report left out two tightenings, to count 2 then 3, with two approvals | Judged as if synced with the last: unmatched |
| A609 | A stale report of a block the pin doesn't follow | No first pin, not judged again: its status stays blocks §5's |
| A610 | A stale co-report whose left-out change, a note, holds the other report of the same block. In order: a proposal and its approval; one report of the block; the note, which reaches that report and pins main only at genesis, so that it fixes no first reports; the stale report, from before the report and the note; a checkpoint | Judged as of the block before, not on a chain that holds its own block: matched |
| A611 | Two stale reports of one block, one from a reach with both approvals a tightening needs and one without. In order: a proposal and one approval; the tightening, which sees only that; a second approval made without seeing the tightening; one report from the reach with both approvals, one from the reach with one; a checkpoint | Both judged again, one open and one closed: unmatched |
| A620 | A600 in the rule language: `count(approve, *, 1)` tightened to 2, or 9 | Unmatched at the pin with rulings and bare, on the chain, its proposal not carried out (P250) |
| A621 | A left-out charter block adds an obligation, under `all[count 1, met]` with no `certified` term | Unmatched at the pin: the obligation binds there |
| A622 | A proposal made under `all[count 1, by(s1, approve)]` lands with s0's approval after a change to count 1 | Unmatched; one made after the change, matched (P251) |
| A623 | A left-out charter block removes the root through which the only approval counts | Matched in its own reach, unmatched at the pin: the synced set's graph (P252) |
| A624 | Main is `by(s0, approve)`, then `by(s1, approve)`; a proposal made under the first | Matched with both approvals, unmatched with s1's alone; from a stale report with s0's alone, matched until the pin, then unmatched |
| A625 | A left-out charter block adds T, and holds a waiver of T for the proposal | Matched at the pin through the waiver, unmatched bare, the waiver in the block's marks |
| A626 | A left-out charter block ends the only approver's seat. In order: s0 proposes and s1 approves; the charter block removes s1's seat and root, from a reach that holds the approval; the report, from the reach before that block; a checkpoint | Matched in its own reach, unmatched at the pin |
| A630 | A stale report leaves out a change of kernel version, under a rule with no `certified` term | Judged again under the new version, matched; a kernel that implements only the old one holds the block (P252) |
| A631 | A proposal made under `certified(1, count 1)` lands after a change to count 1, with a verdict signed before the change, or one after | Unmatched with the first alone, matched with the second: judges sign again (P251) |
| A632 | Only an earlier rule of the span has a `certified` term; a revoked share's waiver sits in a verdict's own reach | Open, closed bare, the waiver named through the verdict |
| A640 | A600 as proofs | From the report: matched, provisional, no re-judgment. From the pin: unmatched, final, the re-judgment shown; a claim of matched is refused. Nothing beyond the pin's reach is needed |
| A641 | A decision proof for A631's proposal, the verdict signed after the change | The certificate lists that verdict both ways, by the earlier rule's term; read off the rule in force alone, refused |
| A650 | p1 carries a standing obligation S; s0 reports p1's block b1, and a throwaway share of s0's reports it naming nothing; s0 lands p, which changes S's region with no evidence for S; the share is revoked without seeing p's landing; a checkpoint pins both (round 1's A1) | b matched in its own reach, where b1 is unmatched; at the pin b1 is matched, b is judged again with b1 as pinned and S on p: unmatched, final. Never revoked, b1 stays unmatched and b matched (P256) |
| A651 | p1 carries S; the charter tightens main; s0, behind it, lands p1 (b1); s1, synced, lands p2 in S's region, two approvals, no evidence for S; a checkpoint (round 1's A2). Also with p2's landing behind the tightening too, and with b1 matched only through a waiver of a charter obligation | b2 unmatched in its own reach, where b1 is matched and S binds; at the pin b1 is unmatched and b2, judged with it as pinned (and in its synced set, also so), matched. Where b1's bare status is the same in b2's reach and at the pin, its status alone differing still judges b2 again (P256) |
| A652 | A landing whose left-out blocks are a note and then a checkpoint holding a veto made after the landing; and one whose left-out note holds such a veto (round 1's A4) | Synced with the last left-out change, not the checkpoint: matched. A left-out note holding a later veto sinks the landing: unmatched (P260) |
| A653 | n stacked stale landings, each pinned by a note that also pins a second commons (round 1's A3) | Matched, judged at its pin once each: 3n - 5 judgments made for n = 4, 8, 12 (P258) |
| A660 | A report unknown bare in its own reach (a verdict false by its result, a pass set aside) that left out main's tightening to count 9, or its removal (round 1's D1) | Unmatched bare: known closed bare at the pin (P257) |
| A661 | Main's entry removed on the span with rulings through a waiver, after a waiver-landed `certified` rule and a verdict whose own reach holds a revoked share's waiver (round 1's D2) | That side reads no rules: closed, open bare, marked by the two line rulings only, no verdict marks (P259) |
| A662 | A311's world with p made after the second line ruling (round 1's A5, O60) | Open, closed bare, marked by the two line rulings; the share's waiver alone changes nothing, with the second line ruling it closes p, and it is named nowhere: P156's pair survives |
| A670 | A650 as proofs | From the report: matched, provisional. From the pin: unmatched, final, the report's own judgment as pinned in its fifth place and no synced judgment; without it, or claimed matched, refused |
| A663 | Bare, a report judged at its pin in its own reach reads a block below whose bare line is unknown at the pin, no known charter block having fixed it, its only own-reach first report naming no proposal (`oracle.py 1200 2 verdicts`, world 1089) | The block below's status and first reports read from one place; unknown bare; a report naming none carries nothing out; no error, and every known bare value as the inert worlds give it |
