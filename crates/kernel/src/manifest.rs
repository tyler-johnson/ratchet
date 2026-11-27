//! Manifests: maps from names to digests, and their roots (§5).
//!
//! A root is the top of a Patricia trie. Its shape depends only on the contents, and each node commits to
//! its whole prefix, so the root of every name under a prefix is itself a node of the tree.

use crate::cbor::{Value, encode};
use crate::id::{Digest, TRIE};
use crate::scope::Range;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A map from names to digests. Copying one is cheap, and so is changing a copy.
#[derive(Clone, Debug, Default)]
pub struct Manifest(Option<Arc<Node>>);

/// Which of a manifest's two roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Root {
    /// Names and digests.
    Full,
    /// Names alone.
    Names,
}

#[derive(Debug)]
struct Node {
    /// Every name below starts with this.
    prefix: Vec<u8>,
    /// The digest of the name that is exactly the prefix.
    value: Option<Digest>,
    /// The rest, by the byte after the prefix.
    children: BTreeMap<u8, Arc<Node>>,
    full: Digest,
    names: Digest,
}

impl Manifest {
    /// An empty manifest.
    pub fn new() -> Self {
        Self::default()
    }

    /// The digest of a name.
    pub fn get(&self, name: &[u8]) -> Option<Digest> {
        let mut node = self.0.as_ref()?;
        loop {
            let rest = name.strip_prefix(node.prefix.as_slice())?;
            match rest.first() {
                None => return node.value,
                Some(byte) => node = node.children.get(byte)?,
            }
        }
    }

    /// This manifest with a name set, or taken out.
    pub fn with(&self, name: &[u8], digest: Option<Digest>) -> Self {
        Manifest(match (&self.0, digest) {
            (Some(node), _) => change(node, name, digest),
            (None, Some(digest)) => Some(leaf(name, digest)),
            (None, None) => None,
        })
    }

    /// This manifest with changes made, or `None` if any name doesn't have the digest it starts from.
    pub fn apply(&self, changes: &[crate::event::Change]) -> Option<Self> {
        changes
            .iter()
            .try_fold(self.clone(), |manifest, (name, from, to)| {
                (manifest.get(name) == *from).then(|| manifest.with(name, *to))
            })
    }

    /// The root.
    pub fn root(&self, view: Root) -> Digest {
        match (&self.0, view) {
            (Some(node), Root::Full) => node.full,
            (Some(node), Root::Names) => node.names,
            (None, _) => hash(&[], Value::Null, Vec::new()),
        }
    }

    /// The manifest of only the names in a range. Whole subtrees inside it are shared, so this costs the
    /// paths to its two ends.
    pub fn restrict(&self, names: &Range) -> Self {
        if names.is_all() {
            return self.clone();
        }
        Manifest(self.0.as_ref().and_then(|node| cut(node, names)))
    }

    /// Names and digests, in order.
    pub fn entries(&self) -> Vec<(Vec<u8>, Digest)> {
        let mut out = Vec::new();
        let mut waiting: Vec<&Arc<Node>> = self.0.iter().collect();
        while let Some(node) = waiting.pop() {
            out.extend(node.value.map(|digest| (node.prefix.clone(), digest)));
            waiting.extend(node.children.values().rev());
        }
        out
    }
}

impl FromIterator<(Vec<u8>, Digest)> for Manifest {
    fn from_iter<I: IntoIterator<Item = (Vec<u8>, Digest)>>(entries: I) -> Self {
        entries
            .into_iter()
            .fold(Manifest::new(), |manifest, (name, digest)| {
                manifest.with(&name, Some(digest))
            })
    }
}

/// A node's digest: its prefix, its value or null, and each child's byte and digest.
fn hash(prefix: &[u8], value: Value, children: Vec<(u8, Digest)>) -> Digest {
    let child = |(byte, digest): (u8, Digest)| {
        Value::Array(vec![Value::Int(i64::from(byte)), digest.value()])
    };
    let children = children.into_iter().map(child).collect();
    let parts = vec![Value::Bytes(prefix.to_vec()), value, Value::Array(children)];
    Digest::of(TRIE, &encode(&Value::Array(parts)))
}

fn node(prefix: Vec<u8>, value: Option<Digest>, children: BTreeMap<u8, Arc<Node>>) -> Arc<Node> {
    let below = |root: fn(&Node) -> Digest| {
        children
            .iter()
            .map(|(byte, child)| (*byte, root(child)))
            .collect()
    };
    let digest = value.map_or(Value::Null, |digest| digest.value());
    let full = hash(&prefix, digest, below(|child| child.full));
    let there = value.map_or(Value::Null, |_| Value::Bool(true));
    let names = hash(&prefix, there, below(|child| child.names));
    Arc::new(Node {
        prefix,
        value,
        children,
        full,
        names,
    })
}

fn leaf(name: &[u8], digest: Digest) -> Arc<Node> {
    node(name.to_vec(), Some(digest), BTreeMap::new())
}

/// Whether every byte string that starts with a prefix is below another: it is above the prefix and
/// doesn't start with it.
fn all_below(prefix: &[u8], other: &[u8]) -> bool {
    other > prefix && !other.starts_with(prefix)
}

/// A node with only the names in a range left below it. `None` if nothing is left.
fn cut(old: &Arc<Node>, range: &Range) -> Option<Arc<Node>> {
    let prefix = old.prefix.as_slice();
    // Every name below starts with the prefix.
    let before = all_below(prefix, range.from());
    let after = range.to().is_some_and(|to| prefix >= to);
    if before || after {
        return None;
    }
    let ends_inside = range.to().is_none_or(|to| all_below(prefix, to));
    // Kept whole: everything below it is in the range, or it is a leaf whose name is.
    let leaf = old.children.is_empty() && old.value.is_some();
    if range.from() <= prefix && ends_inside || leaf && range.contains(prefix) {
        return Some(old.clone());
    }
    let value = old.value.filter(|_| range.contains(prefix));
    // A child can hold names in the range only if its byte is between the bytes the ends have past the
    // prefix, where they start with it.
    let next = |end: &[u8]| {
        end.strip_prefix(prefix)
            .and_then(|rest| rest.first())
            .copied()
    };
    let low = next(range.from()).unwrap_or(u8::MIN);
    let high = range.to().and_then(next).unwrap_or(u8::MAX);
    let children: BTreeMap<u8, Arc<Node>> = old
        .children
        .iter()
        .filter(|(byte, _)| (low..=high).contains(*byte))
        .filter_map(|(byte, child)| Some((*byte, cut(child, range)?)))
        .collect();
    if value.is_none() && children.len() < 2 {
        return children.into_values().next();
    }
    Some(node(old.prefix.clone(), value, children))
}

/// A node with a name below it set or taken out. `None` if nothing is left.
fn change(old: &Arc<Node>, name: &[u8], digest: Option<Digest>) -> Option<Arc<Node>> {
    let Some(rest) = name.strip_prefix(old.prefix.as_slice()) else {
        // The name parts from this node's prefix.
        let Some(digest) = digest else {
            return Some(old.clone());
        };
        let same = old.prefix.iter().zip(name).take_while(|(a, b)| a == b);
        let (prefix, rest) = name.split_at_checked(same.count())?;
        let mut children = BTreeMap::new();
        children.insert(*old.prefix.get(prefix.len())?, old.clone());
        let mut value = Some(digest);
        if let Some(byte) = rest.first() {
            children.insert(*byte, leaf(name, digest));
            value = None;
        }
        return Some(node(prefix.to_vec(), value, children));
    };
    let mut children = old.children.clone();
    let mut value = old.value;
    match (rest.first(), digest) {
        (None, _) => value = digest,
        (Some(byte), _) => {
            let child = match (children.get(byte), digest) {
                (Some(child), _) => change(child, name, digest),
                (None, Some(digest)) => Some(leaf(name, digest)),
                (None, None) => None,
            };
            match child {
                Some(child) => children.insert(*byte, child),
                None => children.remove(byte),
            };
        }
    }
    if value.is_none() && children.len() < 2 {
        // Only its child is left, or nothing.
        return children.into_values().next();
    }
    Some(node(old.prefix.clone(), value, children))
}

#[cfg(test)]
mod tests {
    use super::{Manifest, Root};
    use crate::id::Digest;
    use crate::scope::Range;

    #[test]
    fn a_restricted_trie_is_the_trie_of_what_is_left() {
        let names: [&[u8]; 12] = [
            b"",
            b"a",
            b"ab",
            b"abc",
            b"abd",
            b"b",
            b"b\xff",
            b"b\xff\xff",
            b"c",
            b"dir/",
            b"dir/x",
            b"dir0",
        ];
        let all: Manifest = names
            .iter()
            .enumerate()
            .map(|(n, name)| (name.to_vec(), Digest::of("value", &[n as u8])))
            .collect();
        let mut ends: Vec<Vec<u8>> = names.iter().map(|n| n.to_vec()).collect();
        ends.extend([
            b"a\0".to_vec(),
            b"abc\0".to_vec(),
            b"b\xff\xff\0".to_vec(),
            b"z".to_vec(),
        ]);
        let mut tried = 0;
        for from in &ends {
            for to in ends.iter().map(Some).chain([None]) {
                let Some(range) = Range::new(from.clone(), to.cloned()) else {
                    continue;
                };
                let plain: Manifest = all
                    .entries()
                    .into_iter()
                    .filter(|(n, _)| range.contains(n))
                    .collect();
                let cut = all.restrict(&range);
                for view in [Root::Full, Root::Names] {
                    assert_eq!(cut.root(view), plain.root(view), "{range:?}");
                }
                assert_eq!(cut.entries(), plain.entries());
                tried += 1;
            }
        }
        assert!(tried > 100);
    }
}
