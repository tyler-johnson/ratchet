# Evidence inputs

Status: draft 2. Not normative. Answers O4, and part of O5. Its rules are now in
[foundations](foundations.md), with setting evidence aside added.

## Verdict

**The first rule in foundations 5 and 6 was unsound and has been replaced.** Carrying evidence by its inputs
is right. Listing entries is not enough, however honestly they are listed.

1. **Reads of what isn't there.** A check that lists a range depends on entries nobody has added yet.
   Two of six confirmed landing conflicts we found were this. Scenario A32 also fails as written.
2. **The landing rule doesn't bind the landing to the proposal.** Any extra entry lands under the
   certificate, because it is nobody's input.
3. **A stale pass can come back.** Pass at v1, fail at v2, an unrelated edit at v3: the fail goes stale,
   the pass still matches, and the obligation is `met`.

O4's guess was half right. Naming single absences would have caught neither conflict. **Ranges** would,
and absences and listings are both cases of one input type.

## How carrying goes wrong

| Case | Today | Proposed |
| --- | --- | --- |
| Entry added to a listed range, or shadowing another | Wrong carry | Caught by range |
| Entry changed, removed or renamed | Caught, at times needlessly | Same |
| Names read, contents not | Stale needlessly | `names` view |
| Fail fixed by an addition | Fail carries forever | Caught by range |
| Fail shaken off by an unrelated edit | Earlier pass returns | Contradiction rule |
| Two proposals, shared reads | Caught only for existing entries | Caught |
| Two proposals; one adds a check the other breaks | Wrong carry | Standing obligations |
| Whole-version proposal undoes another's work | Can land | Change must match |
| Evidence about a difference (a review of an edit) | Can't say what it was compared to | Input on the current version |
| Another commons (policy, budget, toolchain) | Can't be named | Named; no shared order |
| Clock, network, services, unpinned toolchain | Wrong carry | `unpinned`, never carries |
| Flaky result | A lucky pass carries | Contradictions stop it carrying. Not prevented |
| Check redefined | Unspecified | Obligation id is the digest of its definition |
| Component under-reports | Wrong carry | Narrowing is a granted power. Not prevented |
| Judge read only part | Their word | Floor on what must be covered |

## The model

**One input type, the slice:**

| Field | Meaning |
| --- | --- |
| `of` | `proposed`, or `current` of a named commons |
| `from`, `to` | Byte strings. Covers names `n` where `from <= n < to` |
| `view` | `full`, or `names` only |
| `root` | Root of the manifest restricted to that range |

An entry is a one-name range. An absence is a one-name range with the empty root. A listing is a prefix
range with `names`. The default is everything. The kernel compares bytes. Globs stay above it: an
observer records a range that covers one. **Widening a slice is always sound.**

**Evidence gains two fields.** `at`: the roots it was made on. `unpinned`: it read something no
commons holds. Evidence whose slices don't match its own `at` is malformed, and a root whose
manifest is missing fails closed.

**Carry.** Evidence counts on the version it was made on. It counts on another only if:

1. every slice has the same root there, and it isn't `unpinned`;
2. its key's grant allows narrowing for that kind. Otherwise its inputs are the whole proposed version
   and every commons the obligation names;
3. its slices cover the obligation's **floor**, where the obligation sets one (P8);
4. it isn't contradicted.

**Contradiction.** Two countable results on one obligation disagree, and one of them would carry to the
version the other was made on. Then neither carries anywhere. Each still counts on its own version.
[Judging](judging.md) draft 3 changes this: only the pass stops carrying, since otherwise one liar's pass
could silence an honest fail. A
re-run can pass there, but carrying again takes slices wide enough to tell the two versions apart. Pass
and fail follow the same rules.

**Landing.** A block is matched when both hold:

1. **It is the proposal's change and nothing else.** Every name the proposal changes had, in the
   previous block, the digest it started from, and now has the proposal's digest. Every other name is
   unchanged. A merge of one entry is a new proposal, or needs evidence from a key granted to attest
   merges.
2. **The decision is still open for the landed version,** re-evaluated over the cut, what earlier blocks
   relied on, and every **standing** obligation. Base evidence and proposal evidence both count.

**Merkle structure.** A Patricia trie over name bytes, ordered, prefix-free, its nodes committing to
absolute prefixes. Its shape depends only on the contents. A prefix slice's root is a node of the tree,
so "nothing under here changed" is one path, and an empty range is proven the same way. Two roots, one
per view. A sparse tree keyed by hashed names proves absence but loses order, so it can't prove a
listing.

**Why the kernel.** Two kernels that match inputs differently decide differently, so slices, `at`,
contradiction, landing and the root format are in. Tracing, globs, naming, merging, audits and flake
rules are out. `names` is precision only and could be cut.

**Who vouches.** The kernel can't. A grant lets a key narrow for a kind: a sandbox or tracer, not the
author. Judges narrow on their word where policy accepts it. A periodic full pass, as an obligation,
bounds how long a wrong carry that a re-run exposes can last.

## What is guaranteed

Assume (a) the check is a function of the answers to its slice queries, (b) every query was recorded,
(c) the manifests are true, and (d) the obligation names what ran. **Then evidence that carries to a
version has the result the check would give there.** The first query is fixed and its answer is
unchanged, so the second query is the same, and so on. So at landing, every obligation in force is met
by evidence made on the landed version, or equal to what would be.

No rule using only existing entries can do this: two versions that agree on every entry read, and
differ by one added name, look the same to it.

A throwaway model of 60,000 random checks and edits: slices carried 25,959 times, 0 wrong. Entries from
the same traces carried 41,154 times, 8,286 wrong. It tests the argument, not the world.

**Not guaranteed:** honest observers, deterministic checks, reads outside every commons, anything that
isn't an obligation, or a consistent view across two commons.

**Checked again, separately.** `research/evidence/landing.py` lands random proposals against four plain
invariants (a budget, links, one head, a shadowed setting) through an honest recorder. It shares no code
with the model above.

| Rule | Landed | Broke an invariant |
| --- | --- | --- |
| Entry lists | 3,190 | 790 |
| Slices | 1,734 | 0 |

These are dense synthetic conflicts, so the rates mean nothing about real projects.

**When evidence disagrees.** `research/evidence/contradiction.py` compares four rules, 1,800 proposals
each.

| | Ignore it | Neither carries | Only fails carry | Re-run and set aside |
| --- | --- | --- | --- | --- |
| Inputs under-reported 30% of the time: broken landings | 12.1% | **8.7%** | 9.7% | 10.0% |
| Same: landed, and good work refused | 819, 308 | **1,068, 0** | 782, 291 | 750, 348 |
| Flakes at 5%: broken landings | 2.6% | 2.7% | 2.6% | 2.3% |
| Flakes at 20%: broken landings | 11.5% | 9.7% | 11.5% | 10.7% |

"Neither carries" is the best of the four when inputs are under-reported. **No rule helps much with
flakes.** It also has a cost: after one bad fail, a check whose slices never change carried to 0 of 100
later versions, and 20 more passes didn't help. Setting evidence aside clears that. The two together
were not simulated.

## Worked examples

- **Fund (A32).** The cap is 10, with 6 granted. Two proposals each add a grant of 3. Each is evidence
  over all of `grant/` and `cap`. The first lands. The root of `grant/` moves, so the second is
  unmatched. Under entries, both land.
- **Manuscript.** "Nothing before chapter 9 names the culprit" reads `[ch-01, ch-09)` in full. An
  interlude `ch-04b` falls inside, so the judgment goes stale. No list of absences could have named it.
- **Review of an edit.** Slices on `proposed` and on `current` for the edited names. If the base
  changes, the review goes stale even when the result reads the same.

## What still defeats it

1. **No common order.** A treasury and an events plan are separate commons. One proposal spends the
   reserve while another, relying on it, books a venue. Each block is valid under its own orderer. Blocks
   should name the foreign heads they relied on, which makes this visible and doesn't prevent it. Things
   that must agree belong in one commons.
2. **A channel nobody watches.** An honest traced run queries a database that an earlier step built.
   The trace is complete for files and wrong about the world.
3. **An honest judge** who didn't read what mattered, above the floor.
4. **Luck.** A race that passes half the time carries until something contradicts it.

## What others do

Checked November 24, 2026, by reading the relevant passages, not whole texts.

| Work | Lesson |
| --- | --- |
| [Predicate locks, 1976](https://jimgray.azurewebsites.net/papers/On%20the%20Notions%20of%20Consistency%20and%20Predicate%20Locks%20in%20a%20Database%20System%20CACM.pdf) | Names this hole: nonexistent tuples, "phantoms", must be locked |
| [FoundationDB](https://apple.github.io/foundationdb/developer-guide.html), [PostgreSQL SSI](https://github.com/postgres/postgres/blob/master/src/backend/storage/lmgr/README-SSI), [optimistic concurrency](https://www.eecs.harvard.edu/~htk/publication/1981-tods-kung-robinson.pdf) | Conflicts on **ranges** of ordered keys; coarser is safe. Validate reads before writing |
| [redo](https://cr.yp.to/redo/honest-nonfile.html), [tup](https://gittup.org/tup/manual.html), [Shake](https://hackage.haskell.org/package/shake/docs/Development-Shake.html) | Dependencies on nonexistent files, "ghost" nodes, tracked listings |
| [ccache](https://ccache.dev/manual/latest.html) direct mode | Admits the hole: a new header that would have been used can be missed |
| [Skyframe](https://bazel.build/reference/skyframe) | A glob depends on directory listings and file state, not contents |
| [Bazel sandboxing](https://bazel.build/docs/sandboxing), [remote execution API](https://github.com/bazelbuild/remote-apis/blob/main/build/bazel/remote/execution/v2/remote_execution.proto) | Undeclared inputs give wrong reuse. The key is the whole input tree; `do_not_cache`; a salt to disown poisoned results |
| [Build Systems à la Carte](https://www.microsoft.com/en-us/research/uploads/prod/2020/04/build-systems-jfp.pdf) | Verifying traces are our match rule. Volatile tasks are `unpinned` |
| [Rattle](https://arxiv.org/pdf/2007.12737), [fsatrace](https://github.com/jacereda/fsatrace) | Tracing can see stats. The hazard proof covers accesses, not absences |
| [Buck2 dep files](https://buck2.build/docs/rule_authors/dep_files/) | Declared inputs stay the outer bound; observation only narrows them |
| Test selection: [Ekstazi](https://users.ece.utexas.edu/~gligoric/papers/GligoricETAL15Ekstazi.pdf), [static](https://www.cs.cornell.edu/~legunsen/pubs/LegunsenETAL16StaticRTSStudy.pdf) | Files tried and not found are recorded. Static class level unsafe in 0.2% of revisions, method level in 10.6%: a warning for O3 |
| [Collaboration conflicts](https://homes.cs.washington.edu/~mernst/pubs/vc-conflicts-fse2011.pdf) | A third of conflicts were build or test failures in merges reported clean |
| [GitHub merge queue](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue), [Zuul](https://zuul-ci.org/docs/zuul/latest/gating.html) | Re-run on the combination, and carry nothing |
| [NSEC](https://www.rfc-editor.org/rfc/rfc4034), [Revocation Transparency](https://www.links.org/files/RevocationTransparency.pdf) | Ordered neighbors prove absence |

Not read: Uber's SubmitQueue paper (blocked), Vesta, DICE, Nix beyond a settings page, Merkle search
trees.

## Measurements

**Sources.** A large private monorepo (Python and TypeScript): all 1,165 changes merged in 16 weeks,
median 1,747 test files. A Go command-line tool (`cli/cli`): the last 1,000 landings. A specification
library (`ethereum/EIPs`): all 7,366 steps. Nothing was executed.

**Method.** A test's inputs are its static import closure plus nearby configuration and lockfiles. The
tested version is the main branch when the last checks started, plus the change.

Landings where the base moved (695 of 1,165, or 60%; tool: 492 of 862 merges):

| Inputs | Evidence that carries, mean | All of it carries | Nothing to re-run* | To re-run*, mean |
| --- | --- | --- | --- | --- |
| Whole tree | 0% | 0% | 0% | all |
| Projects | 47% | 6% | 32% | 15% |
| Directories, full | 51% | 7% | 33% | 12% |
| Files, with recursive listings | 44% | 7% | 32% | 17% |
| Files, with direct listings | 57% | 7% | 35% | 10% |
| Files (today), with or without absences | 58% | 7% | 35% | 9% |
| *Tool:* Files and package listings | 33% | 14% | 37% | 27% |
| *Tool:* Files (today) | 34% | 15% | 38% | 26% |

*Only where base evidence also counts. That matters more than granularity.

| Other results | |
| --- | --- |
| Between pushes in one change, 1,834 pairs, mean carried | files 74%, with listings 73%, tree 1% |
| Between main versions, mean | files 84%, listings 83%, projects 76% |
| Base moved ten or more times (182): nothing to re-run, with listings | 14% |
| Base moved, and it added test files | 71% |
| Change and base touched one file | 18% of all landings, 30.5% of those where the base moved; tool 16% of all |
| A single absence mattered | 0.1% of changes, 0.9% of these landings |
| Test targets its build cache served on main (58 green runs, random) | 99%; largest suite 83% |

**Direct listings cost about two points of carry, recursive ones about 15.** A domain can name siblings
contiguously to avoid the second.

**Carried wrongly.** Three sources, strongest first.

| Source | Result |
| --- | --- |
| Computed exactly: "one head in the ordered migration chain" at every main version | 8 of 145 landings that added a migration broke it, each side fine alone (3 checked directly, 5 inferred from ancestry), each by an added file. In 6 the other side landed after the last push. Then a guard file turned the listing into an entry: 0 of 52 since |
| Main checks, 944 conclusive runs | 6 landing conflicts (0.6%; one is also above). File inputs stale 4. The other 2 were additions, missed even by a perfect list of entries read, and caught by a range |
| Failing checks on changes, 153 runs with named tests | 3 failures that logs suggest were real and the import closure missed: a scan, a registry, a data read |
| Specifications: link and reference checks | 0 wrong passes. Both remote result changes were fails fixed by an addition, which entries would have kept failing |

**Limits.** Six events are too few for a rate, and telling conflicts from flakes took judgment. Of 218
failing test jobs, at least 56 (26%) passed on the same version when re-run, so flakes far outnumber
wrong carries. Static closure misses scans and data files (wrong carries understated) and includes
imports never run (carry understated). 48% of Python tests reach code that lists a directory; treating
it as reading its whole project left 32% of these landings with nothing to re-run. "Caught by a range"
is inferred from what the check reads, not traced. The tool's movement is from branch point, which
overstates it. Base times are approximate. Cached targets include landings where nothing moved.

**Costs.** Closures had a median of 75 (Python) and 216 (TypeScript) files, so slices go in a body by
digest, coalesced into ranges. Matching changes by file bounces about one landing in six, and three in
ten of those where the base moved, so merge attestation matters from the start.
