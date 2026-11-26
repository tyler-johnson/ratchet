//! Counting independent voices (judging §5, counting.md): the largest number of sponsorship paths from
//! roots to a set of voices that share no voice. A maximum flow, with each voice split in two so that it
//! carries one path.

use crate::id::Digest;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Who sponsors whom, and where paths start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Graph {
    /// From a sponsor's or voucher's voice to the voice it reaches.
    pub(crate) edges: BTreeSet<(Digest, Digest)>,
    pub(crate) roots: BTreeSet<Digest>,
}

impl Graph {
    /// How many paths from the roots, or from these as well, reach the targets without sharing a voice,
    /// with some voices taken out first.
    pub(crate) fn count(
        &self,
        extra: &BTreeSet<Digest>,
        targets: &BTreeSet<Digest>,
        gone: &BTreeSet<Digest>,
    ) -> u64 {
        let roots: BTreeSet<&Digest> = self.roots.iter().chain(extra).collect();
        let mut index: BTreeMap<&Digest, usize> = BTreeMap::new();
        let ends = self.edges.iter().flat_map(|(a, b)| [a, b]);
        for v in ends.chain(roots.iter().copied()).chain(targets) {
            if !gone.contains(v) {
                let next = index.len();
                index.entry(v).or_insert(next);
            }
        }
        // 0 is the source, 1 the sink, then each voice's way in and way out.
        let size = index.len().saturating_mul(2).saturating_add(2);
        let mut net = Net::new(size);
        let way_in = |at: usize| at.saturating_mul(2).saturating_add(2);
        let way_out = |at: usize| way_in(at).saturating_add(1);
        for at in index.values() {
            net.add(way_in(*at), way_out(*at));
        }
        for (a, b) in &self.edges {
            if let (Some(a), Some(b)) = (index.get(a), index.get(b))
                && a != b
            {
                net.add(way_out(*a), way_in(*b));
            }
        }
        for root in &roots {
            if let Some(at) = index.get(*root) {
                net.add(0, way_in(*at));
            }
        }
        for target in targets {
            if let Some(at) = index.get(target) {
                net.add(way_out(*at), 1);
            }
        }
        net.flow(0, 1)
    }
}

/// A network with capacity 1 on every arc.
struct Net {
    /// Each arc's head and remaining capacity; an arc's reverse is the one after or before it.
    arcs: Vec<(usize, u8)>,
    from: Vec<Vec<usize>>,
}

impl Net {
    fn new(size: usize) -> Self {
        Net {
            arcs: Vec::new(),
            from: vec![Vec::new(); size],
        }
    }

    fn add(&mut self, a: usize, b: usize) {
        let at = self.arcs.len();
        self.arcs.push((b, 1));
        self.arcs.push((a, 0));
        if let Some(list) = self.from.get_mut(a) {
            list.push(at);
        }
        if let Some(list) = self.from.get_mut(b) {
            list.push(at.saturating_add(1));
        }
    }

    /// The largest flow, by shortest augmenting paths.
    fn flow(&mut self, source: usize, sink: usize) -> u64 {
        let mut total = 0;
        loop {
            let mut came: Vec<Option<usize>> = vec![None; self.from.len()];
            let mut queue = VecDeque::from([source]);
            let mut reached = false;
            while let Some(node) = queue.pop_front() {
                if node == sink {
                    reached = true;
                    break;
                }
                for arc in self.from.get(node).into_iter().flatten() {
                    let Some(&(head, room)) = self.arcs.get(*arc) else {
                        continue;
                    };
                    let fresh = head != source && came.get(head).is_some_and(Option::is_none);
                    if room > 0 && fresh {
                        if let Some(slot) = came.get_mut(head) {
                            *slot = Some(*arc);
                        }
                        queue.push_back(head);
                    }
                }
            }
            if !reached {
                return total;
            }
            let mut node = sink;
            while let Some(arc) = came.get(node).copied().flatten() {
                if let Some(a) = self.arcs.get_mut(arc) {
                    a.1 = 0;
                }
                if let Some(back) = self.arcs.get_mut(arc ^ 1) {
                    back.1 = 1;
                }
                node = self.arcs.get(arc ^ 1).map_or(source, |a| a.0);
            }
            total = total.saturating_add(1);
        }
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::Graph;
    use crate::id::Digest;
    use std::collections::BTreeSet;

    fn v(n: u8) -> Digest {
        Digest::of("voice", &[n])
    }

    fn set(of: &[u8]) -> BTreeSet<Digest> {
        of.iter().map(|n| v(*n)).collect()
    }

    #[test]
    fn paths_share_no_voice() {
        // 0 and 1 are roots. 0 sponsors 2 and 3; 1 sponsors 3; 2 and 3 sponsor 4.
        let edges = [(0, 2), (0, 3), (1, 3), (2, 4), (3, 4)];
        let graph = Graph {
            edges: edges.iter().map(|(a, b)| (v(*a), v(*b))).collect(),
            roots: set(&[0, 1]),
        };
        let none = BTreeSet::new();
        assert_eq!(graph.count(&none, &set(&[2, 3]), &none), 2);
        assert_eq!(graph.count(&none, &set(&[2]), &none), 1);
        assert_eq!(graph.count(&none, &set(&[4]), &none), 1);
        assert_eq!(graph.count(&none, &set(&[2, 3, 4]), &none), 2);
        assert_eq!(graph.count(&none, &set(&[0, 1, 2, 3]), &none), 2);
        assert_eq!(graph.count(&none, &set(&[2, 3]), &set(&[0])), 1);
        assert_eq!(graph.count(&none, &set(&[2]), &set(&[0])), 0);
        assert_eq!(graph.count(&set(&[2]), &set(&[2, 3]), &set(&[0])), 2);
        assert_eq!(graph.count(&none, &set(&[9]), &none), 0);
        assert_eq!(graph.count(&set(&[9]), &set(&[9]), &none), 1);
    }

    #[test]
    fn a_path_found_first_can_be_undone() {
        // Roots a and b; a reaches c and d, b only c. Two paths, a to d and b to c, whatever path is
        // found first, under every naming.
        for salt in 0..24u8 {
            let n = |x: u8| Digest::of("voice", &[x, salt]);
            let edges = [(0, 2), (0, 3), (1, 2)];
            let graph = Graph {
                edges: edges.iter().map(|(a, b)| (n(*a), n(*b))).collect(),
                roots: [n(0), n(1)].into_iter().collect(),
            };
            let targets: BTreeSet<Digest> = [n(2), n(3)].into_iter().collect();
            assert_eq!(graph.count(&BTreeSet::new(), &targets, &BTreeSet::new()), 2);
            // And through a longer chain: roots x, y; x reaches p and q; y reaches p; p and q go on.
            let chain = [(0, 4), (0, 5), (1, 4), (4, 6), (5, 7)];
            let graph = Graph {
                edges: chain.iter().map(|(a, b)| (n(*a), n(*b))).collect(),
                roots: [n(0), n(1)].into_iter().collect(),
            };
            let far: BTreeSet<Digest> = [n(6), n(7)].into_iter().collect();
            assert_eq!(graph.count(&BTreeSet::new(), &far, &BTreeSet::new()), 2);
        }
    }

    /// The fewest voices whose removal leaves no path from a root to a target: by Menger's theorem, the
    /// most paths that share no voice.
    fn cut(edges: &[(u8, u8)], roots: &[u8], targets: &[u8], size: u8) -> u64 {
        let mut best = u64::from(size);
        for mask in 0u32..(1 << size) {
            let out = |x: u8| mask & (1 << x) != 0;
            let mut reached: Vec<u8> = roots.iter().copied().filter(|r| !out(*r)).collect();
            let mut at = 0;
            while let Some(x) = reached.get(at).copied() {
                at += 1;
                for (a, b) in edges {
                    if *a == x && !out(*b) && !reached.contains(b) {
                        reached.push(*b);
                    }
                }
            }
            if !targets.iter().any(|t| reached.contains(t)) {
                best = best.min(u64::from(mask.count_ones()));
            }
        }
        best
    }

    #[test]
    fn counts_are_the_fewest_voices_that_cut() {
        let mut state = 7u64;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % n
        };
        for _ in 0..400 {
            let size = 3 + next(6) as u8;
            let edges: Vec<(u8, u8)> = (0..next(18))
                .map(|_| (next(u64::from(size)) as u8, next(u64::from(size)) as u8))
                .collect();
            let pick = |next: &mut dyn FnMut(u64) -> u64| -> Vec<u8> {
                (0..size).filter(|_| next(3) == 0).collect()
            };
            let roots = pick(&mut next);
            let targets = pick(&mut next);
            let graph = Graph {
                edges: edges.iter().map(|(a, b)| (v(*a), v(*b))).collect(),
                roots: roots.iter().map(|r| v(*r)).collect(),
            };
            let found = graph.count(
                &BTreeSet::new(),
                &targets.iter().map(|t| v(*t)).collect(),
                &BTreeSet::new(),
            );
            assert_eq!(
                found,
                cut(&edges, &roots, &targets, size),
                "{edges:?} {roots:?} {targets:?}"
            );
        }
    }
}
