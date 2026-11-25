//! Every kernel must agree on every signature, including the odd ones.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use curve25519_dalek::constants::{ED25519_BASEPOINT_POINT, EIGHT_TORSION};
use curve25519_dalek::edwards::EdwardsPoint;
use curve25519_dalek::scalar::Scalar;
use kernel::PublicKey;
use kernel::id::{EVENT, GENESIS, pae};
use sha2::{Digest as _, Sha512};
use sim::Signer;

const L: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

#[test]
fn both_algorithms_sign_and_are_bound_to_bytes_and_purpose() {
    for n in 0..8 {
        let signer = Signer::new(n);
        let (key, body) = (signer.public(), [n as u8; 40]);
        let signature = signer.sign(&body);
        assert!(key.verify(EVENT, &body, &signature));
        assert!(!key.verify(GENESIS, &body, &signature), "another purpose");
        assert!(!key.verify(EVENT, &body[1..], &signature), "other bytes");
        assert!(!Signer::new(n + 2).public().verify(EVENT, &body, &signature));
        for bit in (0..512).step_by(7) {
            let mut bad = signature;
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(!key.verify(EVENT, &body, &bad), "bit {bit}");
        }
    }
}

#[test]
fn pae_is_dsses() {
    // The example in DSSE's protocol.
    let expected = b"DSSEv1 29 http://example.com/HelloWorld 11 hello world";
    assert_eq!(
        pae("http://example.com/HelloWorld", b"hello world"),
        expected
    );
}

/// An Ed25519 signature whose `R` and key carry the given torsion.
fn crafted(
    key_torsion: EdwardsPoint,
    r_torsion: EdwardsPoint,
    body: &[u8],
) -> ([u8; 32], [u8; 64]) {
    let (a, r) = (
        Scalar::from(0x1234_5678_9abc_u64),
        Scalar::from(0xfeed_beef_u64),
    );
    let public = (ED25519_BASEPOINT_POINT * a + key_torsion)
        .compress()
        .to_bytes();
    let big_r = (ED25519_BASEPOINT_POINT * r + r_torsion)
        .compress()
        .to_bytes();
    let mut hash = Sha512::new();
    hash.update(big_r);
    hash.update(public);
    hash.update(pae(EVENT, body));
    let k = Scalar::from_bytes_mod_order_wide(&hash.finalize().into());
    let mut signature = [0; 64];
    signature[..32].copy_from_slice(&big_r);
    signature[32..].copy_from_slice((k * a + r).as_bytes());
    (public, signature)
}

#[test]
fn ed25519_is_cofactored() {
    // Cofactorless verifiers refuse most of these. A kernel that did would disagree with the others.
    for key_torsion in EIGHT_TORSION {
        for r_torsion in EIGHT_TORSION {
            let (public, signature) = crafted(key_torsion, r_torsion, b"body");
            let key = PublicKey::ed25519(public).unwrap();
            assert!(key.verify(EVENT, b"body", &signature));
            assert!(!key.verify(EVENT, b"other", &signature));
        }
    }
}

#[test]
fn ed25519_s_has_one_form() {
    let (public, mut signature) = crafted(EIGHT_TORSION[0], EIGHT_TORSION[0], b"body");
    let key = PublicKey::ed25519(public).unwrap();
    assert!(key.verify(EVENT, b"body", &signature));
    let mut carry = 0;
    for (byte, l) in signature[32..].iter_mut().zip(L) {
        let sum = u16::from(*byte) + u16::from(l) + carry;
        *byte = sum as u8;
        carry = sum >> 8;
    }
    assert!(!key.verify(EVENT, b"body", &signature), "s + L");
}

#[test]
fn ed25519_keys_have_one_encoding_and_a_large_order() {
    for torsion in EIGHT_TORSION {
        assert_eq!(PublicKey::ed25519(torsion.compress().to_bytes()), None);
    }
    // y = p + 1 is y = 1 spelled another way; y = p + 3 is a point of large order spelled another way.
    let mut spelled = 0;
    for low in 0..19u8 {
        for sign in [0, 0x80] {
            let mut plain = [0; 32];
            plain[0] = low;
            plain[31] = sign;
            let mut other = [0xff; 32];
            other[0] = 0xed + low.min(0x12);
            other[31] = 0x7f | sign;
            spelled += usize::from(PublicKey::ed25519(plain).is_some());
            assert_eq!(PublicKey::ed25519(other), None, "{low}");
        }
    }
    assert!(spelled > 0, "some of these are keys when spelled properly");
    assert_eq!(PublicKey::ed25519([2; 32]), None, "not on the curve");
}

#[test]
fn p256_takes_either_s_and_one_key_encoding() {
    let Signer::P256(signing) = Signer::new(3) else {
        panic!()
    };
    let signer = Signer::new(3);
    let (key, signature) = (signer.public(), signer.sign(b"body"));
    let parsed = p256::ecdsa::Signature::from_slice(&signature).unwrap();
    let other =
        p256::ecdsa::Signature::from_scalars(parsed.r().to_bytes(), (-parsed.s()).to_bytes())
            .unwrap();
    assert_ne!(other, parsed);
    assert!(key.verify(EVENT, b"body", &other.to_bytes().into()));
    let long = signing.verifying_key().to_sec1_point(false);
    assert_eq!(
        PublicKey::from_parts(2, long.as_bytes()),
        None,
        "uncompressed"
    );
    let short = signing.verifying_key().to_sec1_point(true);
    assert_eq!(PublicKey::from_parts(2, short.as_bytes()), Some(key));
    assert_eq!(PublicKey::from_parts(1, short.as_bytes()), None);
    assert_eq!(PublicKey::from_parts(3, short.as_bytes()), None);
    assert_eq!(PublicKey::p256([4; 33]), None);
    for tag in (0..=255).filter(|tag| *tag != 2 && *tag != 3) {
        let mut other: [u8; 33] = short.as_bytes().try_into().unwrap();
        other[0] = tag;
        assert_eq!(PublicKey::p256(other), None, "tag {tag}");
    }
    assert!(!key.verify(EVENT, b"body", &[0; 64]));
    assert_eq!(format!("{key:?}"), "P-256 key");
    assert_eq!(format!("{:?}", Signer::new(2).public()), "Ed25519 key");
}
