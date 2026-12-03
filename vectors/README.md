# Test vectors

The vectors here are the contract between the models in `research/` and any implementation of the kernel. The reference kernel reads them in `crates/sim/tests`, and `check.py` is an independent reader of what the kernel writes.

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
of [proofs](../docs/proofs.md). `crates/sim/tests/proofs.rs` builds each proof again as bytes, with real keys, encodings,
signatures and ids, checks it with the kernel's checker on checkers that see the same proofs in the same order, and
compares every outcome; `proofs_cases.rs` covers what the model can't express.

Those vectors are version 1's: the models that made them judged every version as version 1 does. `vectors/v2` holds
version 2's (rules carried forward, [decisions](../docs/decisions.md) P250 to P279), written by the same scripts since that
design, `python3 research/judging/dump.py 110 1 vectors/v2/judging.json vectors/v2/judging-answers.json`,
`python3 research/verdicts/dump.py 60 1 vectors/v2/verdicts.json vectors/v2/verdicts-answers.json` and
`python3 research/proofs/dump.py 30 1 vectors/v2/proofs.json vectors/v2/proofs-answers.json`; each world says
the rules it was judged under (`judging`), and the same tests read them under that version. `vectors/v3` holds
version 3's (a share's obligations, P281 to P289 and P323), from the same three commands with `v3` for `v2`, and
`vectors/v3/events.json`, real share bytes listing obligations and share bodies that aren't one, from
`cargo run -p sim --bin vectors3`.

`vectors/events.json` comes from `cargo run -p sim --bin vectors`. Larger sets are made the same way and passed with
`WORLDS` and `ANSWERS`, as in `WORLDS=w.json ANSWERS=a.json cargo test --release --test verdicts`.

