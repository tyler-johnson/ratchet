//! Making keys, genesis and events, well formed or not.

use kernel::cbor::{self, Map, Value};
use kernel::id::{EVENT, pae};
use kernel::{Digest, Event, PublicKey, Signature};
use p256::ecdsa::signature::Signer as _;

/// A key that can sign.
pub enum Signer {
    /// Ed25519.
    Ed25519(Box<ed25519_zebra::SigningKey>),
    /// P-256.
    P256(p256::ecdsa::SigningKey),
}

impl Signer {
    /// The same key every time for the same number. Odd numbers are P-256.
    pub fn new(n: u64) -> Self {
        let mut seed = [7; 32];
        seed[..8].copy_from_slice(&n.to_be_bytes());
        if n.is_multiple_of(2) {
            Signer::Ed25519(Box::new(ed25519_zebra::SigningKey::from(seed)))
        } else {
            Signer::P256(p256::ecdsa::SigningKey::from_slice(&seed).unwrap())
        }
    }

    /// The public half.
    pub fn public(&self) -> PublicKey {
        match self {
            Signer::Ed25519(key) => PublicKey::ed25519(key.verification_key().into()),
            Signer::P256(key) => {
                let point = key.verifying_key().to_sec1_point(true);
                PublicKey::p256(point.as_bytes().try_into().unwrap())
            }
        }
        .unwrap()
    }

    /// Signs an event's bytes.
    pub fn sign(&self, body: &[u8]) -> Signature {
        let message = pae(EVENT, body);
        match self {
            Signer::Ed25519(key) => key.sign(&message).to_bytes(),
            Signer::P256(key) => {
                let signature: p256::ecdsa::Signature = key.sign(&message);
                signature.to_bytes().into()
            }
        }
    }
}

/// A map with integer keys.
pub fn fields(entries: impl IntoIterator<Item = (i64, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        assert!(map.insert(Value::Int(key), value), "repeated key");
    }
    Value::Map(map)
}

fn name(name: &str) -> Value {
    Value::Bytes(name.as_bytes().to_vec())
}

/// A capability over every commons. An empty end is open.
pub fn cap(actions: (&str, &str), names: (&str, &str)) -> Value {
    let end = |to: &str| if to.is_empty() { Value::Null } else { name(to) };
    Value::Array(vec![
        name(actions.0),
        end(actions.1),
        Value::Null,
        name(names.0),
        end(names.1),
    ])
}

/// A share's body, or a seat's content.
pub fn share(key: &PublicKey, caps: Vec<Value>, may_share: bool, max: Option<i64>) -> Value {
    let ending = |max| Value::Array(vec![Value::Int(1), Value::Int(max)]);
    let mut entries = vec![
        (0, key.value()),
        (1, Value::Array(caps)),
        (2, Value::Bool(may_share)),
    ];
    entries.extend(max.map(|max| (3, Value::Array(vec![ending(max)]))));
    fields(entries)
}

/// A share's body listing obligations, definitions as formats §8 writes them (kernel version 3, formats §4).
pub fn share_obliging(
    key: &PublicKey,
    caps: Vec<Value>,
    may_share: bool,
    max: Option<i64>,
    obligations: Vec<Value>,
) -> Value {
    let Value::Map(mut map) = share(key, caps, may_share, max) else {
        unreachable!("a share's body is a map")
    };
    assert!(map.insert(Value::Int(4), Value::Array(obligations)));
    Value::Map(map)
}

/// A revocation's body.
pub fn unshare(share: &Digest, honor: &[(Digest, Digest)]) -> Value {
    let mut map = Map::new();
    for (grant, event) in honor {
        assert!(
            map.insert(grant.value(), event.value()),
            "repeated honored chain"
        );
    }
    fields([(0, share.value()), (1, Value::Map(map))])
}

/// The rule `all[count(approve, every seat, n), none(veto, every seat)]`: n approvals and no veto.
pub fn approvals(n: i64) -> Value {
    let every = || Value::Array(vec![name(""), Value::Null]);
    let count = Value::Array(vec![
        Value::Int(3),
        name("approve"),
        every(),
        Value::Int(n),
        Value::Int(0),
    ]);
    let none = Value::Array(vec![Value::Int(6), name("veto"), every(), Value::Int(0)]);
    Value::Array(vec![Value::Int(0), Value::Array(vec![count, none])])
}

/// Genesis bytes with these seats, each a name and its content and each a root, a commons called
/// `main`, and one approval and no veto deciding anything.
pub fn genesis(seats: &[(&str, Value)]) -> Vec<u8> {
    let mut entries: Vec<(String, Vec<u8>)> = seats
        .iter()
        .map(|(seat, content)| (format!("seat/{seat}"), cbor::encode(content)))
        .collect();
    entries.extend(
        seats
            .iter()
            .map(|(seat, _)| (format!("root/{seat}"), cbor::encode(&fields([])))),
    );
    entries.push(("commons/main".into(), cbor::encode(&fields([]))));
    entries.push(("rule/charter".into(), cbor::encode(&approvals(1))));
    entries.push(("rule/main".into(), cbor::encode(&approvals(1))));
    genesis_of(&entries)
}

/// Genesis bytes with these charter entries, listing kernel version 1.
pub fn genesis_of(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    genesis_listing(entries, vec![Value::Int(1)])
}

/// Genesis bytes with these charter entries and this list of kernel versions.
pub fn genesis_listing(entries: &[(String, Vec<u8>)], versions: Vec<Value>) -> Vec<u8> {
    let mut charter = Map::new();
    for (entry, content) in entries {
        assert!(charter.insert(name(entry), Value::Bytes(content.clone())));
    }
    cbor::encode(&fields([
        (0, Value::Int(kernel::genesis::PROTOCOL)),
        (1, Value::Int(1)),
        (2, Value::Array(versions)),
        (3, Value::Map(charter)),
        (6, Value::Bytes(vec![9; 16])),
    ]))
}

/// An event being written.
#[derive(Clone)]
pub struct Draft {
    /// The ledger's id.
    pub ledger: Digest,
    /// The kind.
    pub kind: &'static str,
    /// The grant.
    pub under: Digest,
    /// The place in the chain.
    pub seq: i64,
    /// The one before.
    pub prev: Option<Digest>,
    /// Others known.
    pub seen: Vec<Digest>,
    /// The body.
    pub body: Value,
    /// A time, which also makes otherwise equal events differ.
    pub time: i64,
}

impl Draft {
    /// The bytes to sign.
    pub fn bytes(&self) -> Vec<u8> {
        let mut seen = self.seen.clone();
        seen.sort();
        seen.dedup();
        cbor::encode(&fields([
            (0, self.ledger.value()),
            (1, Value::Text(self.kind.into())),
            (2, self.under.value()),
            (3, Value::Int(self.seq)),
            (4, self.prev.map_or(Value::Null, |id| id.value())),
            (5, Value::Array(seen.iter().map(Digest::value).collect())),
            (6, Value::Array(vec![Value::Int(0), self.body.clone()])),
            (7, Value::Int(self.time)),
        ]))
    }

    /// Its id, whether or not it's an event.
    pub fn id(&self) -> Digest {
        Digest::of(EVENT, &self.bytes())
    }

    /// Signed, for the wire.
    pub fn wire(&self, signer: &Signer) -> Vec<u8> {
        let bytes = self.bytes();
        Event::seal(&bytes, &signer.sign(&bytes))
    }
}
