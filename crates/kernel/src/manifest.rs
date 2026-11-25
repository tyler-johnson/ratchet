//! Manifests: maps from names to digests, and their roots (§5).
//!
//! A root is the top of a Patricia trie. Its shape depends only on the contents, and each node commits to
//! its whole prefix, so the root of every name under a prefix is itself a node of the tree.

use crate::cbor::{Value, encode};
use crate::id::{Digest, TRIE};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A map from names to digests. Copying one is cheap, and so is changing a copy.
#[derive(Clone, Debug, Default)]
pub struct Manifest(Option<Arc<Node>>);

/// Which of a manifest's two roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
