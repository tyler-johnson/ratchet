# assay

> Working name. Design stage, with the kernel's first half built: bytes, keys, events, authority, the
> charter, and blocks. Evidence, obligations and the rule language are next.

assay is software that connects agents and people so they can work together on anything, across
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
| [docs/formats.md](docs/formats.md) | Bytes, events, authority, rules, genesis |
| [docs/blocks.md](docs/blocks.md) | The charter, lines and forks, what an event is worth, other commons. Normative |
| [docs/counting.md](docs/counting.md) | How independent voices are counted |
| [docs/evidence-inputs.md](docs/evidence-inputs.md) | When evidence still holds, why, and what was measured |
| [docs/constitution.md](docs/constitution.md) | Who decides, how that's written down, and how it's amended |
| [docs/any-project.md](docs/any-project.md) | Work beyond engineering: what holds up, what breaks |
| [docs/person-signing.md](docs/person-signing.md) | One way to hold a key: a phone |
| [docs/scenarios.md](docs/scenarios.md) | The settings and attacks the design must handle; the simulator's specification |
| [docs/decisions.md](docs/decisions.md) | What's decided, what's proposed, what's open |
| [docs/prior-art.md](docs/prior-art.md) | What others do, with what we checked and what we haven't |

## Code

| Crate | Is |
| --- | --- |
| `crates/kernel` | The reference kernel. Pure: no files, network, clock or randomness |
| `crates/sim` | Signs events and builds worlds to test it with |

```
cargo test                                   # the kernel against its tests and the model's answers
python3 vectors/check.py                     # an independent reader of what the kernel writes
python3 research/blocks/sim.py 1000          # the model, attacked
python3 research/blocks/mutants.py 150       # the model, broken rule by rule
```

`vectors/blocks.json` and its answers come from `research/blocks/dump.py`, and `vectors/events.json` from
`cargo run -p sim --bin vectors`. Larger sets are made the same way and passed with `WORLDS` and `ANSWERS`.

## License

[MIT](LICENSE)
