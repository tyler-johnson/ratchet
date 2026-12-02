# Ratchet

> Design stage, with the kernel built: bytes, keys, events, authority, the charter, blocks,
> judging: obligations, evidence, rulings, who counts, and the rule language, and verdicts: judges who stand
> between an orderer and a landing, kernel versions, and what a pin sees, and proofs: what one can say, its bytes, and
> the checker that verifies one without the ledger. The strength report is designed and modeled, in a fifth draft, and
> forks of a ledger are designed to fit later.

Ratchet is software that connects agents and people so they can work together on anything, across
different machines, operators and models, with no shared server and no shared vendor.

At the center is a small **kernel** that knows keys, grants, evidence and decisions, and nothing about
who holds a key or what the work is. **Everything else is built on it:** how members connect, what
process they follow, what they make.

- **A key has exactly the authority granted to it.** Whoever holds it has it.
- **The group is the infrastructure.** Any member re-runs the kernel and signs its verdict.
- **Authority decides outcomes, never facts.** Whoever decides, the record stays honest about what was
  met, what was waived or set aside, and by which key.

Software is the first domain.

## Documents

| Document | What it settles |
| --- | --- |
| [docs/foundations.md](docs/foundations.md) | The kernel: guarantees, grants, events, evidence, decisions. Normative |
| [docs/building-on.md](docs/building-on.md) | What sits on top, and advice for builders |
| [docs/formats.md](docs/formats.md) | Bytes, events, authority, rules, genesis. Proposed as normative |
| [docs/blocks.md](docs/blocks.md) | The charter, lines and forks, what an event is worth, other commons. Proposed as normative |
| [docs/judging.md](docs/judging.md) | Obligations, evidence, rulings, who counts, and the rule language. Proposed as normative |
| [docs/verdicts.md](docs/verdicts.md) | Verdicts, certificates, the `certified` term, kernel versions, acts and what a pin sees. Proposed as normative |
| [docs/proofs.md](docs/proofs.md) | Proofs: what one can say, what it is, its bytes and how it's checked without the ledger. Draft 15 |
| [docs/strength.md](docs/strength.md) | The strength report: the fewest voices that carry out each decision with everything they can do on their own, who each needs and who can stop or stall it, growth and capture, and question 7, each value it shows with a witness that replays, under every charter a maker may still cite. Draft 5 |
| [docs/counting.md](docs/counting.md) | How independent voices are counted |
| [docs/evidence-inputs.md](docs/evidence-inputs.md) | When evidence still holds, why, and what was measured |
| [docs/constitution.md](docs/constitution.md) | Who decides, how that's written down, and how it's amended |
| [docs/any-project.md](docs/any-project.md) | Work beyond engineering: what holds up, what breaks |
| [docs/person-signing.md](docs/person-signing.md) | How strongly a key stands for a person: identity, key and sight grades, levels 0 to 5, and a phone signer |
| [docs/scenarios.md](docs/scenarios.md) | The settings and attacks the design must handle; the simulator's specification |
| [docs/decisions.md](docs/decisions.md) | What's decided, what's proposed, what's open |
| [docs/prior-art.md](docs/prior-art.md) | What others do, with what we checked and what we haven't |
| [docs/plugins.md](docs/plugins.md) | How the trial's plugins talk to its core, sign nothing themselves, and bring in signals. Draft 1, not normative |

## Code

| Crate | Is |
| --- | --- |
| `crates/kernel` | The reference kernel. Pure: no files, network, clock or randomness. `Ledger::new` judges under every kernel version genesis lists, by its one set of rules; `Ledger::implementing` is a kernel that lacks some, and holds what it can't judge. `proof::prove` makes a proof's bytes, and `proof::Checker` checks one without the ledger, keeping the events of what it accepts for deltas |
| `crates/sim` | Signs events and builds worlds to test it with. `tests/worlds` builds the models' worlds again, for `tests/judging.rs`, `tests/verdicts.rs` and `tests/proofs.rs`; `tests/*_cases.rs` cover what the models can't express |
| `crates/client` | The trial's core library: keys, signing, the store, state and publishing, and the plugin protocol. Knows no git, GitHub or Linear |
| `crates/cli` | `ratchet`, the trial's command line: core commands, plugin discovery, hooks, templates and pushed intake. See [its README](crates/cli/README.md) |
| `plugins/*` | `git`, `github`, `linear`, `flow`, `review`, `work` and `mux`, each its own binary, with Python and TypeScript SDKs; `examples/feedback-source` is a signal source |

```
cargo test                                   # the kernel against its tests and the model's answers
python3 vectors/check.py                     # an independent reader of what the kernel writes
python3 research/blocks/sim.py 1000          # the model, attacked
python3 research/blocks/mutants.py 150       # the model, broken rule by rule
python3 research/judging/sim.py 1000         # judging, modeled on top of blocks, attacked
python3 research/judging/mutants.py 200      # and broken rule by rule
python3 research/judging/oracle.py 1200 1    # bare, against the worlds with every waiver and set-aside inert
python3 research/judging/oracle.py 1200 1 verdicts   # the same, on worlds with verdicts
python3 research/verdicts/sim.py 400 1       # verdicts, modeled on top of judging, attacked and raced
python3 research/verdicts/mutants.py 200     # and broken rule by rule
EXT=1 python3 research/verdicts/nest14.py 300 1   # rulings that cancel, nested at random depth, removed one at a time
python3 research/proofs/sim.py 100 1         # proofs, modeled on top of verdicts, attacked
python3 research/proofs/mutants.py 100       # and broken rule by rule
python3 research/strength/sim.py 300 1       # the strength report, against an oracle that replays every coalition's moves
python3 research/strength/mutants.py 20      # and broken rule by rule
cargo run --release -p sim --bin cost 20000  # the kernel's cost on a busy world, and a proof's
scripts/equiv.sh <old-tree> <new-tree> 100 2000  # two kernels, compared on seeded worlds and every order
```

`vectors/judging.json` and its answers come from `research/judging/dump.py`: every hand-built scenario of
`research/judging/sim.py`, then random worlds, then as many worlds for rulings on the charter, whose bare line differs and
whose bare values are sometimes `"unknown"`, by
`python3 research/judging/dump.py 110 1 vectors/judging.json vectors/judging-answers.json`.
`crates/sim/tests/judging.rs` builds them again with real keys, encodings, signatures, tries and ids, and compares
every refusal, line, chain, status, level and judgment. The random worlds are grown from the blocks model's, so they
check everything blocks did as well.

`vectors/verdicts.json` and its answers come from `research/verdicts/dump.py`: every model the hand-built scenarios
of `research/verdicts/sim.py` make, the judging scenarios run on that model, then random worlds with certified rules,
lying, stale and copying judges, attacks and things that aren't events, then race worlds for what a pin sees, then
worlds for marks at a pin and in a block's marks, then judging's worlds for rulings on the charter, some of them offered
as well to a kernel that lacks a version, by
`python3 research/verdicts/dump.py 60 1 vectors/verdicts.json vectors/verdicts-answers.json`.
`crates/sim/tests/verdicts.rs` builds them again the same way and compares everything judging does, and which bytes
are events and which are held, every verdict's truth, every report's match, statuses with `held`, judged decisions,
the verdicts each `certified` term counts, every re-judgment at a first pin, block marks and permitted acts.

`vectors/proofs.json` and its answers come from `research/proofs/dump.py`: every proof the scenarios of
`research/proofs/sim.py` check, and every one its random worlds hand a checker, each written as another implementation
builds it from its own copy of the world, with the outcome the model's checker gives, by
`python3 research/proofs/dump.py 30 1 vectors/proofs.json vectors/proofs-answers.json`. They are the contract for a port
of [proofs](docs/proofs.md). `crates/sim/tests/proofs.rs` builds each proof again as bytes, with real keys, encodings,
signatures and ids, checks it with the kernel's checker on checkers that see the same proofs in the same order, and
compares every outcome; `proofs_cases.rs` covers what the model can't express.

Those vectors are version 1's: the models that made them judged every version as version 1 does. `vectors/v2` holds
version 2's (rules carried forward, [decisions](docs/decisions.md) P250 to P279), written by the same scripts since that
design, `python3 research/judging/dump.py 110 1 vectors/v2/judging.json vectors/v2/judging-answers.json`,
`python3 research/verdicts/dump.py 60 1 vectors/v2/verdicts.json vectors/v2/verdicts-answers.json` and
`python3 research/proofs/dump.py 30 1 vectors/v2/proofs.json vectors/v2/proofs-answers.json`; each world says
the rules it was judged under (`judging`), and the same tests read them under that version.

`vectors/events.json` comes from `cargo run -p sim --bin vectors`. Larger sets are made the same way and passed with
`WORLDS` and `ANSWERS`, as in `WORLDS=w.json ANSWERS=a.json cargo test --release --test verdicts`.

## License

[MIT](LICENSE)
