# Contributing

Thanks for looking. Ratchet is early, and its design still moves, so the most useful contributions right now are
questions, reports and small fixes.

## Issues

Open an issue for:

- a bug, with the steps or a failing test,
- a place where the documents disagree with each other or with the code,
- a question about the design, or a case you think it doesn't handle.

Security problems are the exception: report them privately, as [SECURITY.md](SECURITY.md) describes.

## Pull requests

Small fixes are welcome as pull requests: a bug, a typo, a test, a clearer error message. For anything bigger, open an
issue first and say what you'd change, so we can agree on the approach before you spend time on it. That goes
double for these:

- **The kernel and the normative documents** (`crates/kernel`, and the `docs/` files the README marks normative).
  A change to what the kernel decides starts as a change to the specification, then to the models in `research/`,
  then to the vectors, and only then to the kernel.
- **Event and proof formats.** Ledgers and proofs written today must still be read the same way later.

Before you open one, run what CI runs:

```
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
python3 vectors/check.py
python3 scripts/models.py
```

If you changed a model in `research/`, also run its `sim.py` and `mutants.py` at the sizes the README lists.

## Style

- Commit messages are one plain sentence in the imperative, saying what the change does: "Refuse a ruling from a
  share that may only propose", not "fix: rulings".
- Write American spelling.
- Tests never reach a real service. Use the fakes in `plugins/http` and the stand-ins in `crates/cli/tests`.

## License

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE), like the rest of the
repository.
