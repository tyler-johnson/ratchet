//! A manifest's roots depend on its contents and nothing else.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Value, encode};
use kernel::id::TRIE;
use kernel::{Digest, Manifest, Root};
use sim::Rng;
use std::collections::BTreeMap;

type Plain = BTreeMap<Vec<u8>, Digest>;

/// The root, from its definition: the longest shared prefix, then one node for each byte that can follow.
fn plain_root(entries: &[(Vec<u8>, Digest)], view: Root) -> Digest {
    let shared = |a: &[u8], b: &[u8]| a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let first = entries.first().map_or(&[][..], |(name, _)| name);
    let length = entries
        .iter()
        .map(|(name, _)| shared(first, name))
        .min()
        .unwrap_or(0);
    let mut value = Value::Null;
    let mut groups: BTreeMap<u8, Vec<(Vec<u8>, Digest)>> = BTreeMap::new();
    for (name, digest) in entries {
        match (name.get(length), view) {
            (None, Root::Full) => value = digest.value(),
            (None, Root::Names) => value = Value::Bool(true),
            (Some(byte), _) => groups
                .entry(*byte)
                .or_default()
                .push((name.clone(), *digest)),
        }
    }
    let child = |(byte, group): (&u8, &Vec<(Vec<u8>, Digest)>)| {
        let root = plain_root(group, view);
        Value::Array(vec![Value::Int(i64::from(*byte)), root.value()])
    };
    let children = groups.iter().map(child).collect();
    let parts = vec![
        Value::Bytes(first[..length].to_vec()),
        value,
        Value::Array(children),
    ];
    Digest::of(TRIE, &encode(&Value::Array(parts)))
}

fn check(manifest: &Manifest, plain: &Plain) {
    let entries: Vec<_> = plain.clone().into_iter().collect();
    assert_eq!(manifest.entries(), entries);
    for view in [Root::Full, Root::Names] {
        assert_eq!(manifest.root(view), plain_root(&entries, view));
    }
}

fn digest(rng: &mut Rng) -> Digest {
    Digest::of("test", &[rng.below(4) as u8])
}

#[test]
fn roots_follow_their_definition_however_they_were_reached() {
    let mut rng = Rng::new(4);
    for _ in 0..300 {
        let (mut manifest, mut plain) = (Manifest::new(), Plain::new());
        check(&manifest, &plain);
        for _ in 0..40 {
            let length = rng.below(5);
            let name: Vec<u8> = (0..length)
                .map(|_| [0, b'a', b'b', 255][rng.below(4)])
                .collect();
            assert_eq!(manifest.get(&name), plain.get(&name).copied());
            if rng.below(3) > 0 {
                let digest = digest(&mut rng);
                manifest = manifest.with(&name, Some(digest));
                plain.insert(name, digest);
            } else {
                manifest = manifest.with(&name, None);
                plain.remove(&name);
            }
            check(&manifest, &plain);
        }
        let mut shuffled: Vec<_> = plain.clone().into_iter().collect();
        rng.shuffle(&mut shuffled);
        check(&shuffled.into_iter().collect(), &plain);
    }
}

#[test]
fn a_prefix_is_one_node() {
    let mut rng = Rng::new(5);
    for _ in 0..200 {
        let plain: Plain = (0..rng.below(20))
            .map(|_| {
                let name = (0..1 + rng.below(4))
                    .map(|_| b'a' + rng.below(3) as u8)
                    .collect();
                (name, digest(&mut rng))
            })
            .collect();
        for prefix in [&b"a"[..], b"ab", b"cb"] {
            let under = |plain: &Plain| -> Vec<_> {
                let inside = plain.iter().filter(|(name, _)| name.starts_with(prefix));
                inside.map(|(n, d)| (n.clone(), *d)).collect()
            };
            // Changing anything outside the prefix leaves its root alone.
            let mut other = plain.clone();
            other.insert(b"zz".to_vec(), digest(&mut rng));
            let root = |plain: &Plain| plain_root(&under(plain), Root::Full);
            assert_eq!(root(&plain), root(&other));
        }
    }
}

#[test]
fn views_differ_in_what_they_notice() {
    let (a, b) = (Digest::of("test", b"a"), Digest::of("test", b"b"));
    let one = Manifest::new().with(b"x", Some(a));
    let other = Manifest::new().with(b"x", Some(b));
    assert_ne!(one.root(Root::Full), other.root(Root::Full));
    assert_eq!(one.root(Root::Names), other.root(Root::Names));
    let more = one.with(b"y", Some(a));
    assert_ne!(one.root(Root::Names), more.root(Root::Names));
    assert_eq!(more.with(b"y", None).root(Root::Full), one.root(Root::Full));
    let empty = one.with(b"x", None);
    assert_eq!(empty.root(Root::Full), Manifest::new().root(Root::Full));
    assert_eq!(empty.root(Root::Full), empty.root(Root::Names));
}

#[test]
fn changes_start_from_what_is_there() {
    let (a, b) = (Digest::of("test", b"a"), Digest::of("test", b"b"));
    let one = Manifest::new().with(b"x", Some(a));
    let name = || b"x".to_vec();
    let changed = one
        .apply(&[(name(), Some(a), Some(b)), (b"y".to_vec(), None, Some(a))])
        .unwrap();
    assert_eq!(changed.get(b"x"), Some(b));
    assert_eq!(changed.get(b"y"), Some(a));
    assert!(one.apply(&[(name(), None, Some(b))]).is_none());
    assert!(one.apply(&[(name(), Some(b), None)]).is_none());
    assert!(one.apply(&[(b"z".to_vec(), Some(a), None)]).is_none());
    assert!(
        one.apply(&[(name(), Some(a), None)])
            .unwrap()
            .entries()
            .is_empty()
    );
}
