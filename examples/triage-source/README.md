# A triage source

A source plugin for reports that carry personal data: feedback with a customer's document, a session recording, a
support ticket. The process diagnoses them in a controlled place and lets only typed fields cross into delivery
([plugins](../../docs/plugins.md) §10). This plugin is that boundary.

It runs the team's own triage command where the reports are kept: a script, or an agent's skill run headless. The
command prints one JSON object a line per report: `id`, `created`, `kind`, `severity`, `about`, `layer`, `replay`,
`key`, and `digest` (or `text`, which is digested and dropped). The plugin checks each field against a closed list in
`[triage]`, builds the signal's summary itself from those fields, and signs a signal with the source's key. A value
outside its list becomes `other`; an item it can't read safely is skipped and counted, never echoed. Nothing free
crosses in an id either: the report's id is kept as a keyed digest, the key that gathers repeats is built from the
listed values, `created` must be an ISO 8601 time, and with a secret in `$RATCHET_TRIAGE_SALT` digests are HMACs, so a
short text can't be found by guessing.

```
ratchet --key-env RATCHET_SOURCE_TRIAGE_KEY triage pull     # from the machine or job that can read the reports
ratchet signal list
ratchet problem open positioning:resolve-none --signals 1a2b3c,4d5e6f --verdict confirmed \
  --layer positioning --replay exact --reproduction tests/positioning/resolve_none.test.ts \
  --summary "resolve-none when a heading is styled as normal text" --issue ENG-12
ratchet intent ready ENG-12 --agent <key> --checks checks.md
```

`problem open` is a member's step, or an agent's under a member's grant: it frames signals as one problem, says where
it lies and how it reproduces, points at a minimized reproduction (never the original content), and links the signals
to the issue, so the intent for that issue names them and their source hears when the work lands.

The configuration is in the docstring of `ratchet_triage.py`. `crates/cli/tests/triage.rs` runs it against a stand-in
triage command whose output carries customer text, and checks none of it reaches the ledger.
