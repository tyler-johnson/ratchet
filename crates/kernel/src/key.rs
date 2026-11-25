//! Public keys and signatures (§2).

use crate::cbor::Value;
use crate::id::pae;
use curve25519_dalek::edwards::CompressedEdwardsY;
use p256::ecdsa::signature::Verifier as _;
use std::fmt;

const ED25519: i64 = 1;
const P256: i64 = 2;

/// A public key in its one valid encoding. The algorithm belongs to the key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(Alg);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alg {
    Ed25519([u8; 32]),
    P256([u8; 33]),
}

/// A signature's bytes. The signer's key says how to read them.
pub type Signature = [u8; 64];

impl PublicKey {
    /// An Ed25519 key. Must be canonical and not of small order.
    pub fn ed25519(bytes: [u8; 32]) -> Option<Self> {
        let point = CompressedEdwardsY(bytes).decompress()?;
        let canonical = point.compress().to_bytes() == bytes;
        (canonical && !point.is_small_order()).then_some(PublicKey(Alg::Ed25519(bytes)))
    }

    /// A P-256 key, compressed.
    pub fn p256(bytes: [u8; 33]) -> Option<Self> {
        let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(&bytes).ok()?;
        // SEC1 has another form of the same length, so reading isn't enough.
        let canonical = key.to_sec1_point(true).as_bytes() == bytes;
        canonical.then_some(PublicKey(Alg::P256(bytes)))
    }

    /// Reads `[alg, public]`.
    pub fn from_parts(alg: i64, public: &[u8]) -> Option<Self> {
        match alg {
            ED25519 => Self::ed25519(public.try_into().ok()?),
            P256 => Self::p256(public.try_into().ok()?),
            _ => None,
        }
    }

    /// `[alg, public]`.
    pub fn value(&self) -> Value {
        let (alg, public) = match &self.0 {
            Alg::Ed25519(b) => (ED25519, b.to_vec()),
            Alg::P256(b) => (P256, b.to_vec()),
        };
        Value::Array(vec![Value::Int(alg), Value::Bytes(public)])
    }

    /// Whether this key signed these bytes for this purpose.
    pub fn verify(&self, purpose: &str, body: &[u8], signature: &Signature) -> bool {
        let message = pae(purpose, body);
        match &self.0 {
            // ZIP-215: cofactored, so every kernel agrees on every signature.
            Alg::Ed25519(public) => {
                let signature = ed25519_zebra::Signature::from_bytes(signature);
                ed25519_zebra::VerificationKey::try_from(*public)
                    .is_ok_and(|key| key.verify(&signature, &message).is_ok())
            }
            // Either form of `s`.
            Alg::P256(public) => {
                let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(public);
                let signature = p256::ecdsa::Signature::from_slice(signature);
                matches!((key, signature), (Ok(k), Ok(s)) if k.verify(&message, &s).is_ok())
            }
        }
    }
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Alg::Ed25519(_) => "Ed25519 key",
            Alg::P256(_) => "P-256 key",
        })
    }
}
