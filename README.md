# Ratchet

[![CI](https://github.com/tyler-johnson/ratchet/actions/workflows/ci.yml/badge.svg)](https://github.com/tyler-johnson/ratchet/actions/workflows/ci.yml)

Ratchet turns the rules agents usually just read into policy enforced by a small kernel, the same way every time, so
no agent can skip or override it.

> **Status: early.** The kernel is built and tested against executable models of its specification. The tools for
> using it on a real repository (the `ratchet` command line and its plugins) are a trial: they have been tested only
> against stand-ins for GitHub, Linear and coding agents, and haven't run with a team yet. Formats and commands may
> still change. Don't rely on it for anything you can't redo.

## Why

Teams that work with coding agents keep their rules in prose: a contributing guide, a review checklist, a note that
the payments path needs a second reviewer. An agent may read that and still not act on it, and nothing checks
afterward that the work followed it. Review falls back on a person reading every diff and watching every session.

Ratchet keeps those rules, and every decision made under them, in one signed record inside your repository. A small
kernel reads the record and answers one question for each change: may it land, and if not, what's missing. The answer
comes from signed events, not from anyone's say-so:

- **A key has exactly the authority granted to it.** An agent works under a narrow key that may propose a change and
  nothing else. Its approval counts as nobody's. CI's key may sign test results but never approve.
- **Decisions are computed, not asserted.** "Approved" isn't a label someone sets. Anyone can run the kernel on the
  same events and get the same answer.
- **Rules change only by decision.** The rules are themselves a proposal judged under the rules before the change, so
  nobody quietly loosens a gate.
- **No server.** Each machine holds a full copy of the record, in the repository's own git objects. Machines sync
  with each other directly, and through any git remote.

Most of what makes agents' work trustworthy is checks a team writes: types, lint rules, tests, checks of a running
app, models. Ratchet doesn't write them. It records that each one ran, on which commit and under whose key, and lets
the team decide in its charter where those results are enough and where a person must still rule.

The kernel knows keys, grants, evidence and decisions, and nothing about what the work is. Software is the first
domain built on it.

## How it works

The record is a **ledger**: an append-only set of signed events, stored under `refs/ratchet/events`.

| Part | What it is |
| --- | --- |
| Genesis | The first event: the constitution, meaning who holds which rights and which rules apply |
| Seat | A person's key and what it may do |
| Share | A narrower key a seat grants, for an agent or for CI |
| Commons | A thing changes are judged against, such as the `main` branch |
| Proposal | A signed change: these files, from this base |
| Obligation | Something a proposal must carry before it lands, such as "the tests pass" |
| Evidence | A signed result toward an obligation, naming the commit it ran on |
| Ruling | A person's approve or veto on a proposal |
| Block | A landing: the commons moves to the proposal's tree |

A rule is a short expression the kernel evaluates. For example, "every obligation met, an approval from someone other
than the author, and no veto" is:

```
all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]
```

Everything that knows an outside system is a **plugin**: an executable that speaks JSON over stdin and stdout, in any
language. Plugins read the ledger and add work, findings and evidence. They can't change what the kernel decides.

| Plugin | Does |
| --- | --- |
| `git` | The software domain: a commit's tree as a manifest, proposals, landings, a pre-push hook |
| `github` | The required `ratchet` status, CI's guarded signing with a job per check, approvals mirrored per member |
| `linear` | Links to issues, a comment per issue, Done on a landing, issues for signals |
| `flow` | Signals, intents and acceptance checks frozen before work starts |
| `review` | Findings that can only escalate, review rounds, and the work queue |
| `work`, `session`, `pipeline` | A machine that claims work and runs a role's agents unattended |
| `agent-claude`, `agent-codex`, `agent-command`, `agent-linear` | Agents, each a plugin; none is built in |
| `mux`, `gate`, `live`, `ops` | Sessions a person can watch, machine resources, live checks, pause and notifications |

`plugins/sdk` has the protocol's framing for Python and TypeScript, and `examples/` has two source plugins written in
Python.

## Try it

You need git and the Rust toolchain that `rust-toolchain.toml` names (rustup picks it up). It's tested on Linux, macOS
and Windows. On Windows the signer (`ratchet signer serve`) isn't there, since it listens on a Unix socket, and the
end-to-end tests of the multiplexer, session, pipeline, live-check, operator and agent plugins run only on Unix
([crates/cli/README.md](crates/cli/README.md#tests)).

```
git clone https://github.com/tyler-johnson/ratchet && cd ratchet
cargo install --path crates/cli          # ratchet
cargo install --path plugins/git         # ratchet-git, needed for any git repository
```

Then, in a repository of your own with a git remote:

```
ratchet key new                 # a key in your config directory, never inside a repository
ratchet init --template         # writes ratchet.toml with your key in the first seat; add your team's and CI's keys
ratchet init && ratchet sync    # genesis, and the branch as it stands

git switch -c fix-login && ...commit... && git push -u origin fix-login
ratchet propose                 # propose the commit at HEAD
ratchet sync
ratchet status                  # every open proposal, and what each is missing
ratchet evidence run --obligation tests -- cargo test   # from a seat that may give that evidence, such as CI's
ratchet approve <proposal>      # from someone other than the author
ratchet land fix-login          # the block and the fast-forward, pushed together
ratchet prove fix-login         # a proof anyone can check without the ledger
```

The default rules need an approval from a second member and CI's evidence, so trying it alone means making a second
key and a CI key, and naming them in `ratchet.toml`.

The [command line's README](crates/cli/README.md) covers the rest: a team's keys and `ratchet.toml`, GitHub and
Linear, agents, the daemon that syncs machines and runs work, the signer that keeps keys out of other processes, and
the gaps the trial has found so far.

## What's in this repository

| Path | Is |
| --- | --- |
| `crates/kernel` | The reference kernel. Pure: no files, network, clock or randomness |
| `crates/sim` | Signed worlds for testing the kernel against the models' answers |
| `crates/client` | The library the tools share: keys, the store, state, proofs and the plugin protocol |
| `crates/cli` | `ratchet`: the core commands, the daemon, the board and the signer |
| `plugins/` | The plugins above, each its own binary |
| `docs/` | The specification and design documents |
| `research/` | Executable Python models of each part of the specification, with attacks and mutants |
| `vectors/` | Test vectors the models produce and the kernel must reproduce ([how they're made](vectors/README.md)) |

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
| [docs/strength.md](docs/strength.md) | The strength report: what it would take to capture or stall a constitution, with a witness for each answer. Draft 5 |
| [docs/counting.md](docs/counting.md) | How independent voices are counted |
| [docs/evidence-inputs.md](docs/evidence-inputs.md) | When evidence still holds, why, and what was measured |
| [docs/constitution.md](docs/constitution.md) | Who decides, how that's written down, and how it's amended |
| [docs/any-project.md](docs/any-project.md) | Work beyond engineering: what holds up, what breaks |
| [docs/person-signing.md](docs/person-signing.md) | How strongly a key stands for a person: identity, key and sight grades, levels 0 to 5, and a phone signer |
| [docs/scenarios.md](docs/scenarios.md) | The settings and attacks the design must handle; the simulator's specification |
| [docs/decisions.md](docs/decisions.md) | What's decided, what's proposed, what's open |
| [docs/prior-art.md](docs/prior-art.md) | What others do, with what we checked and what we haven't |
| [docs/plugins.md](docs/plugins.md) | How plugins talk to the core, sign nothing themselves, and bring in signals. Not normative |
| [docs/ready.md](docs/ready.md) | Questions that name what they decide, answers only a person gives, the author's ready, and a session for the person. Built, all but the draft mirror. Not normative |

## Checking the kernel

Every test is offline: git repositories in temporary directories, and fakes for GitHub, Linear and agents. Nothing
reaches a real service.

```
cargo test --release                         # the whole workspace, the kernel against the models' answers included
cargo clippy --all-targets -- -D warnings && cargo fmt --check
python3 vectors/check.py                     # an independent reader of what the kernel writes
python3 scripts/models.py                    # most models below on a few worlds, as CI runs them
```

Each part of the specification also has an executable model that is attacked and broken rule by rule:

```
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

## Contributing

Issues and small fixes are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) says how, and what to discuss first.
Report security problems privately, as [SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE)
