//! Changes a later block put back: a name a block changed that a later block set again to the value it
//! had before, while the first block's value still stood. Manifest values are digests of what a name
//! holds (a git commons's are of each file's content and mode), so this finds a domain's reverts without
//! the domain, whatever the commit that made them says.

use kernel::event::Change;
use std::collections::BTreeMap;

/// One block's change put back by a later block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutBack {
    /// The later block, by its place in the list given.
    pub by: usize,
    /// The names it put back, rising.
    pub names: Vec<Vec<u8>>,
}

/// For each block's change, in chain order, the later blocks that put back names it changed, in order.
/// A name is put back to the block that last changed it, so undoing a revert puts back the revert.
pub fn put_back(changes: &[&[Change]]) -> Vec<Vec<PutBack>> {
    let mut out: Vec<Vec<PutBack>> = vec![Vec::new(); changes.len()];
    // For each name: the block that last changed it, and the value it had before that block.
    let mut last: BTreeMap<&[u8], (usize, Option<kernel::Digest>)> = BTreeMap::new();
    for (j, change) in changes.iter().enumerate() {
        for (name, from, to) in change.iter() {
            if let Some((k, before)) = last.get(name.as_slice())
                && to == before
                && let Some(list) = out.get_mut(*k)
            {
                match list.last_mut() {
                    Some(p) if p.by == j => p.names.push(name.clone()),
                    _ => list.push(PutBack {
                        by: j,
                        names: vec![name.clone()],
                    }),
                }
            }
            last.insert(name.as_slice(), (j, *from));
        }
    }
    out
}
