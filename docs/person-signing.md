# Holding a key on a phone

Status: draft 1. Not normative. The kernel knows only that a key signed. This is one good way to hold
one.

Where a power belongs to a person, a ruling under it has to come from that person, not from
software on their computer. A laptop that
runs agents all day can't establish that by itself. **The default signer is a phone app.**

## Why a phone

- People already carry one, and it can hold a key in hardware behind a fingerprint or face.
- It is a separate machine from the one running agents.
- It has a screen. **The signer can show the person what they are signing,** worked out by the
  phone itself and not supplied by the laptop.

The kernel compiles for phones, so the app can verify a ruling request the same way any
validator does.

## It looks like Authy but works differently

Authy generates one-time codes from a secret that the checking party also holds. Whoever can
check a code can forge one, and a code can't be checked years later by someone else. Rulings
need a public-key signature over the exact ruling. The experience can be the same: a prompt, a
glance, a face scan.

Passkeys are closer, since they sign with a public key. They are tied to a web origin, and a
generic passkey prompt is not designed to show the content of a decision. They may serve as a
lower level.

## Flow without a server

1. The laptop records a ruling request in the ledger.
2. The phone gets it: by syncing with the team's git remote, or from the laptop by QR code or
   local network.
3. The phone runs the kernel and shows the item, why it reached a person, what is proven,
   refuted and waived, and what the ruling would change.
4. The person confirms. The phone signs.
5. The signed ruling goes back the same way. The courier is untrusted, since it can't alter it.

| Way in | Phone needs | Risk |
| --- | --- | --- |
| Courier (QR or local network) | No credentials | The laptop can withhold events, such as a refutation |
| Independent sync | Read access to the remote | Sees what the remote has |

The constitution can require independent sync for consequential rulings.

**Notifications.** A push needs a sender, and that is infrastructure. The default nudge is
whatever the team already has (the forge's own notifications, chat) with a link that opens the
app. A team may add a relay that carries no content and that nothing trusts.

## Levels of presence

| Level | Proves | Examples |
| --- | --- | --- |
| 0 | A device key signed | Laptop key |
| 1 | Someone touched something | FIDO security key through OpenSSH |
| 2 | Presence, verified by PIN or biometric | Passkey with user verification |
| 3 | Presence, on a separate device that showed the content itself | Phone app |

A constitution can require a level as an attested attribute. The kernel doesn't interpret it.

## Limits

- **Presence is not always in the signature.** An OpenSSH security-key signature covers a "user
  present" flag. A plain signature from a phone's hardware key has no such flag: the phone
  enforces presence, and others learn it only from attestation or from trusting enrollment.
- **Attestation has a cost offline.** Android's verifies a certificate chain and a revocation
  list, so an offline verifier needs a cached copy.
- **Someone has to publish the app** under an app store account. The signer protocol is open, so
  other apps and hardware keys can implement it.
- **Phones get lost.** A person enrolls more than one signer, or relies on recovery.
- **People tire of prompts.** A signer shows only what needs a person. A prompt that is always
  accepted is a measure to watch.

## Algorithms

ECDSA P-256 is confirmed on Android StrongBox and on security keys, and is expected on Apple's
Secure Enclave (not yet checked). The protocol names an algorithm per key and can retire one,
since records have to outlive today's algorithms.
