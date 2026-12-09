# Prior art

Checked on November 24, 2026. "Summary" means a page was too long to read in full and the point
came from a summary of it: check it before depending on it.

| Work | What we take | What differs, or is missing |
| --- | --- | --- |
| [Radicle](https://radicle.dev/guides/protocol) | Identity document with delegates and a threshold, per-peer namespaces in one git store, signed refs, the default branch established by threshold. Closest in spirit | Collaboration, not evidence. Ties among concurrent operations can break by commit hash, where we keep a disagreement |
| [TUF](https://theupdateframework.github.io/specification/latest/) | Threshold roles, delegation, root replacement signed by both old and new (summary) | Counts keys and is silent on people. Freeze protection uses expiry, so it needs a trusted clock |
| [in-toto Statement](https://github.com/in-toto/attestation/blob/main/spec/v1/statement.md) | A typed claim about subjects named by digest. `gitTree` and `gitCommit` are [supported digests](https://github.com/in-toto/attestation/blob/main/spec/v1/digest_set.md) | Single claims, no process |
| [in-toto test-result](https://github.com/in-toto/attestation/blob/main/spec/predicates/test-result.md) | Vocabulary for results | No list of expected tests, so completeness has to come from policy |
| [DSSE](https://github.com/secure-systems-lab/dsse/blob/master/protocol.md) | Signs exact bytes with their type. Multiple signatures over unique keys, threshold left to the application | No roles |
| [SLSA verification summary](https://slsa.dev/spec/v1.1/verification_summary) | A verifier's result, under a named policy, over input attestations | One verifier, no threshold, and it says it does not protect against a compromised verifier. v1.1 is retired; v1.2 not read |
| [Transparency-log witnesses](https://github.com/C2SP/C2SP/blob/main/tlog-witness.md) | A witness signs only a view consistent with what it saw before. A quorum prevents split views | One log with one operator. The pages don't define quorum policy |
| [RFC 9162](https://datatracker.ietf.org/doc/html/rfc9162) | Merkle inclusion and consistency proofs | Not read in full |
| [Keybase teams](https://book.keybase.io/docs/teams/design) | Device keys under a person, role-based admission, typed sequential links | The pages read are silent on revocation position and quorums |
| [OpenSSH security keys](https://github.com/openssh/openssh-portable/blob/master/PROTOCOL.u2f) | A signature that covers a user-present flag | No user-verified flag defined on that page |
| [Android Keystore](https://developer.android.com/privacy-and-security/keystore) and [attestation](https://developer.android.com/privacy-and-security/security-key-attestation) | P-256 in StrongBox, and a certificate chain others can verify | Needs a revocation list. Not established that attestation covers user authentication |
| [SOPS](https://github.com/getsops/sops) with age | Newcomers propose a key and existing holders admit it | Any holder can admit anyone. Grants decryption, where ours grants the right to sign |
| [All Code Is Slop (Except Mine)](https://ai.engineer/talks/O_zcc6Xl12g-all-code-is-slop-except-mine), Lauren Tan, 2026 (checked December 9) | Prose last: a correction becomes a lint rule, or an API that can't be misused. Reviewers read verification artifacts. The revert rate (about 0.5% at roughly 11,000 pull requests a month) as the measure | A talk, not a protocol. It enforces what code looks like, not who decided. Which pull requests may merge themselves isn't recorded anywhere a reader can check |

## Not checked yet

- Apple Secure Enclave algorithms, access control and App Attest (the pages did not load).
- WebAuthn user-verification flags, and what a passkey prompt displays (page truncated).
- Radicle's reduction from signed refs to canonical state, and its replication scope rules.
- Secure Scuttlebutt and other signed-log systems. Sigstore's signing identities.
- Systems that name code by content across revisions (for O3).
