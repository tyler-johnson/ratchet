# Security

Ratchet's whole purpose is that no key gets more authority than it was granted, so a flaw in that is the kind of bug
we most want to hear about. Examples include a way to land a change the rules should refuse, to make an approval
count that shouldn't, to forge or replay an event, or to get two kernels to disagree on the same ledger.

## Reporting a vulnerability

Please report it privately: on this repository's **Security** tab, choose **Report a vulnerability**. Don't open a
public issue, pull request or discussion about it.

A useful report says:

- what you did, as a list of steps or a failing test,
- what the kernel or command line answered, and
- what the specification says it should have answered, citing the section of `docs/` if you can.

You'll get a reply within a week. Once a fix is ready, we'll agree with you on when to publish it, and credit you
unless you'd rather not be named.

## What's covered

The kernel (`crates/kernel`), the formats and rules it reads (`docs/formats.md`, `docs/judging.md`,
`docs/verdicts.md`, `docs/proofs.md`), proofs and `check-proof`, key storage and the signer in `crates/client` and
`crates/cli`, and the plugins in `plugins/`.

Ratchet is early (see the README's status note). It hasn't been audited, and nothing it produces should yet be
trusted for anything you can't redo. There are no supported releases yet: fixes land on `main`.
