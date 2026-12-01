# Holding a key as a person

Status: draft 2. Not normative. The kernel knows only that a key signed. This says how strongly a key stands for a
person, in words a group can require, and one good way to hold one. Draft 1 had one scale, presence; section 2 splits
it in three and adds the levels above it.

Where a power belongs to a person, a ruling under it has to come from that person, not from software on their
computer. A laptop that runs agents all day can't establish that by itself.

## 1. What a group can require

A group running Ratchet may answer to someone else: a regulator, a customer, an auditor, a fund's donors. Those
requirements are about people, not about our software, so they are stated here in a form a constitution can name: "our
stewards hold level 4 keys", "a release needs a level 3 approval".

Three questions decide how much a signature from a person's key is worth:

| Scale | Asks | Existing scales it follows |
| --- | --- | --- |
| **Identity**, I0 to I3 | Who holds the key, and how that was checked | NIST identity assurance (IAL), eIDAS levels of assurance |
| **Key**, K0 to K3 | How the key is held, and whether it can be copied | NIST authenticator assurance (AAL), FIDO certification levels |
| **Sight**, P0 to P4 | Whether a person was there, and what they were shown | None that we found. WebAuthn's "user present" and "user verified" flags are its first two steps |

The scales are separate because they fail separately. A key checked in person can sit in a file on a laptop, and a key
in the best hardware can belong to nobody in particular. A **level** (section 3) is a named combination, so a group can
require one word and an auditor can read what it means.

## 2. The scales

### Identity

| Grade | Means | How it's usually done | Close to |
| --- | --- | --- | --- |
| I0 | A key. Nothing is known about who holds it | An agent's session key | No identity |
| I1 | Claimed. The holder said who they are, and nobody checked | Self-enrollment | IAL1, eIDAS low |
| I2 | Checked remotely. Evidence of identity was verified by an attester the group trusts | ID document and live check, or vouched by members who know the person | IAL2, eIDAS substantial |
| I3 | Checked in person. The person was verified face to face and the key was enrolled at that meeting | A key ceremony, a notary, a national eID at its highest level | IAL3, eIDAS high |

### Key

| Grade | Means | Examples | Close to |
| --- | --- | --- | --- |
| K0 | A software key. Whoever copies the file has it | A key file on a laptop | AAL1 |
| K1 | Synced. Each use needs the person's PIN or biometric, but the key travels between devices inside an encrypted vault | A passkey in a password manager or a platform's synced keychain; a password manager's SSH agent | AAL2, where the sync service meets NIST's conditions for syncable authenticators |
| K2 | Bound to hardware. It can't leave the device, and each use needs a PIN or biometric | A device-bound passkey, a phone's secure element, a security key with a PIN | AAL3 |
| K3 | Bound to certified hardware, and the device's attestation was checked when the key was enrolled | A security key certified at FIDO L2 or above, or validated to FIPS 140 level 2 or above | AAL3, with the hardware's certification on record |

### Sight

| Grade | Proves | Examples |
| --- | --- | --- |
| P0 | A device signed. No person needed to be there | A laptop key, an agent's key |
| P1 | Someone touched something | A FIDO security key through OpenSSH |
| P2 | A person was there, verified by PIN or biometric, on the machine that asked | A passkey with user verification on the laptop |
| P3 | A person was there, on a separate device that worked out what they were signing and showed it | The phone signer of section 5 |
| P4 | As P3, but the screen is driven by the secure hardware itself, from a proof it checked, so a compromised phone can't show one thing and sign another | Hardware with its own trusted display. Needs [proofs](proofs.md) light enough for that hardware (O29). None exists for Ratchet yet |

Draft 1's levels 0 to 3 are P0, P1, P2 and P3.

## 3. Levels

A level is the least grade on each scale. A group may require a level, or the grades themselves.

| Level | Identity | Key | Sight | For |
| --- | --- | --- | --- | --- |
| 0 | I0 | K0 | P0 | Agents and sessions. Never a person's power |
| 1 | I1 | K1 | P2 | A person, for everyday work |
| 2 | I2 | K2 | P2 | A known person on hardware |
| 3 | I2 | K2 | P3 | A known person who saw the decision on a separate device |
| 4 | I3 | K3 | P3 | A person checked face to face, on certified hardware, who saw the decision on a separate device |
| 5 | I3 | K3 | P4 | Level 4 with a trusted display. Not yet possible |

Where a requirement comes from outside, name the outside scale too. "NIST AAL3" means the key meets NIST's text as NIST
writes it, which our table only approximates; certifying that is the group's job, not ours.

**A level is an attribute** ([foundations](foundations.md)). A key the constitution trusts for it attests "level 4",
or each grade. The kernel matches the words and never interprets them. Names to use, so groups can read each other's
records: `level/0` to `level/5`, `identity/0` to `identity/3`, `key/0` to `key/3`, `sight/0` to `sight/4`.

```toml
[attributes]
"level/4"  = { attested_by = "membership-stewards" }
"sight/3"  = { attested_by = "membership-stewards" }

[[grant]]
to       = "steward"
may      = ["approve", "waive", "veto"]
scope    = "everything"
requires = ["level/4"]

[decisions.release]
approve  = { count = 2, requires = ["sight/3"] }
```

Illustrative only, as in [constitution](constitution.md). Attestations aren't built in the kernel yet (formats §6).

**What an attester vouches for, and when.** Identity is checked once, at enrollment. A key's grade is a fact about the
device, checked at enrollment from its attestation where it has one (K3 needs it). Sight can't be read from a signature
at all: a plain signature from a phone's secure element looks like any other, so P3 means "this key is held only by a
signer that shows the decision", and the attester vouches for how it was enrolled. A rotated key is attested again. A
group that stops trusting an attester revokes its attestations, and the keys fall to what's still attested.

## 4. Not a signer's level

Some protections are about the decision, not about the key, and belong in the constitution:

| Protection | Against | How |
| --- | --- | --- |
| **Independent sync** | A courier that withholds events, such as a refutation | The signer reads the team's remote itself (section 5) |
| **A second seat** | One lost, stolen or coerced key | `count` over seats that share no root ([counting](counting.md)) |
| **Time to object** | A rushed or coerced ruling, a stolen key used quickly | The decision waits some blocks of a commons that ticks (O11), and a veto can land meanwhile |

The strongest practical setup today is level 3 or 4 with all three: it defends against more than any one device can.

## 5. A signer on a phone

The default signer for a person's power is a phone:

- People already carry one, and it can hold a key in hardware behind a fingerprint or face.
- It is a separate machine from the one running agents.
- It has a screen. **The signer can show the person what they are signing,** worked out by the phone itself and not
  supplied by the laptop.

The kernel compiles for phones, so the signer can verify a ruling request the same way any validator does.

### What exists, checked November 28, 2026

No product we know of does P3 for Ratchet: those that sign arbitrary bytes show nothing, and those that show content
sign their own formats.

| Option | Gives | Gap |
| --- | --- | --- |
| **Passkeys** (the phone's platform, or a password manager as the provider) | A P-256 key, a biometric, and the laptop-shows-a-code, phone-signs flow. The challenge can be the event's digest | The signature covers WebAuthn's own bytes, so the kernel needs wrapped signatures (formats §2, not built). The prompt names a site, not the decision. Synced passkeys are K1, device-bound ones K2 |
| **Password managers' SSH agents** | An Ed25519 key in the vault, a prompt per use, already used to sign commits | Its signatures are OpenSSH's signed-data format, a wrapper formats doesn't list yet. On the laptop, so P2 at most. K1 |
| **Security keys** | Raw P-256, which formats accepts, or OpenSSH's security-key format with its "user present" flag | No screen: P1 or P2. K2 or K3 |
| **Wallet apps for cryptocurrency** | A phone app that shows a message before signing it, paired by a code | A curve Ratchet doesn't accept, and pairing through the vendor's relay |
| **Push-approval apps** | The experience we want | The key belongs to the vendor's service, not the person, and nobody can check a signature years later |

### The plan: passkeys and a page

1. The kernel implements WebAuthn wrapped signatures. Then every passkey provider is a signer, password managers
   included.
2. A static page, on a site the group controls, runs the kernel compiled to WebAssembly in the phone's browser.
3. The page works out the ruling, shows what is proven, refuted and waived and what the ruling would change, and only
   then asks the passkey to sign, with the event's digest as the challenge.

That is P3 with the passkeys people already have, and no app store. It is weaker than a native app in two ways: the
person trusts the code the site serves, and the system prompt says "sign in to" the site, not "approve this ruling". A
native app can follow on the same open protocol.

Passkeys are tied to a web origin; a WebAuthn key's grant names its site and origin (formats §2), so one key can't
pass as another.

### Flow without a server

1. The laptop records a ruling request in the ledger.
2. The phone gets it: by syncing with the team's git remote, or from the laptop by QR code or local network.
3. The phone runs the kernel and shows the item, why it reached a person, what is proven, refuted and waived, and what
   the ruling would change.
4. The person confirms. The phone signs.
5. The signed ruling goes back the same way. The courier is untrusted, since it can't alter it.

| Way in | Phone needs | Risk |
| --- | --- | --- |
| Courier (QR or local network) | No credentials | The laptop can withhold events, such as a refutation |
| Independent sync | Read access to the remote | Sees what the remote has |

The constitution can require independent sync for consequential rulings.

**Notifications.** A push needs a sender, and that is infrastructure. The default nudge is whatever the team already
has (the forge's own notifications, chat) with a link that opens the signer. A team may add a relay that carries no
content and that nothing trusts.

### Before the phone: a signer process on the laptop

The trial takes a first step: `ratchet signer` ([the trial's README](../crates/cli/README.md)), a process that holds
a person's key so the tools and agents beside it don't, and signs only what that key's policy allows, asking the
person first for rulings and charter changes. It raises no grade by itself. Its key is still K0: in a file, or handed
to it at start. Its question runs on the machine that asked, where other software of the same user can script the
screen, so a yes there is P1 at best. What it adds is the seam: a key in the laptop's secure hardware, a security key
or the phone above is another holder behind the same policy, and the policy's "confirm rulings" is where a P2 or P3
prompt goes.

## 6. Limits

- **One-time codes aren't signatures.** A code comes from a secret the checking party also holds: whoever can check
  one can forge one, and nobody else can check it years later. Rulings need a public-key signature over the exact
  ruling. The experience can be the same: a prompt, a glance, a face scan.
- **Attestation has a cost offline.** Android's verifies a certificate chain and a revocation list, so an offline
  verifier needs a cached copy. Synced passkeys generally attest nothing useful.
- **Phones get lost.** A person enrolls more than one signer, or relies on recovery. A synced passkey is its own
  recovery, at K1.
- **People tire of prompts.** A signer shows only what needs a person. A prompt that is always accepted is a measure
  to watch.
- **Our grades approximate the outside scales,** they don't certify against them. The mapping is a reading of their
  texts as checked below.

## 7. Algorithms

ECDSA P-256 is confirmed on Android StrongBox and on security keys, and is expected on Apple's Secure Enclave (not
yet checked). Synced passkeys are P-256 too. The protocol names an algorithm per key and can retire one, since records
have to outlive today's algorithms.

## Sources

Checked November 28, 2026, from search summaries; read the texts before depending on them.

- NIST SP 800-63-4, final July 2025: syncable authenticators such as synced passkeys can meet AAL2 where the sync
  service meets its conditions; exportable keys don't meet AAL3. https://pages.nist.gov/800-63-4/
- FIDO authenticator certification levels L1, L2, L3, L3+, each including the one below.
  https://fidoalliance.org/certification/authenticator-certification-levels/
- eIDAS levels of assurance low, substantial, high (Implementing Regulation (EU) 2015/1502), amended by Regulation
  (EU) 2024/1183 for the European Digital Identity Wallet.
  https://ec.europa.eu/digital-building-blocks/sites/display/DIGITAL/eIDAS+Levels+of+Assurance
