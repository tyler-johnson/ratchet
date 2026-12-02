//! Range-based set reconciliation over the sorted set of paths two peers hold, so a pair that differs by
//! k paths of n exchanges about k·log(n) parts, not the n paths a whole list would carry.
//!
//! A range is every path from `lo` (included) up to `hi` (excluded; none: to the end). Its fingerprint is
//! the XOR of a hash of each path in it, with their count; two ranges with the same fingerprint hold the
//! same paths. One end starts with the whole set split in [`BRANCH`] ranges; the other answers each range
//! whose fingerprint differs from its own: with its own paths there, when it holds at most [`SMALL`], or
//! else with that range split again by its own paths. Each end answers in turn, so the ranges narrow
//! until each is small enough to list. An end that receives a list holds both sides of that range: it
//! gives what the other lacks and asks for what it lacks itself, and that range is done. Answers depend
//! only on the message and the set, so an end keeps no state between messages.

use client::hex;
use client::{Error, Result};
use serde_json::{Value as Json, json};
use sha2::{Digest as _, Sha256};

/// The ranges a range whose fingerprint differs is split into.
pub(crate) const BRANCH: usize = 16;
/// A range holding at most this many paths is answered with its list.
pub(crate) const SMALL: usize = 16;
/// Ranges in one message.
pub(crate) const MAX_PARTS: usize = 4096;
const FP: usize = 16;

/// A fingerprint: the XOR of each path's hash.
type Fp = [u8; FP];

fn hash(path: &str) -> Fp {
    let mut h = Sha256::new();
    h.update(b"ratchet path set v1\n");
    h.update(path.as_bytes());
    let full: [u8; 32] = h.finalize().into();
    let mut out = [0u8; FP];
    out.copy_from_slice(full.get(..FP).unwrap_or(&[0u8; FP]));
    out
}

fn xor(a: &Fp, b: &Fp) -> Fp {
    let mut out = *a;
    for (o, x) in out.iter_mut().zip(b) {
        *o ^= x;
    }
    out
}

/// A sorted set of paths, with what makes any range's fingerprint quick: each path's hash, and the XOR
/// of every hash before each place.
#[derive(Default)]
pub(crate) struct Set {
    paths: Vec<String>,
    hashes: Vec<Fp>,
    /// `prefix[i]` is the XOR of the first `i` hashes.
    prefix: Vec<Fp>,
}

impl Set {
    /// The set of `paths`, given in rising order, each once; hashes `old` has already are taken from it.
    pub(crate) fn new<'a>(paths: impl IntoIterator<Item = &'a String>, old: &Set) -> Set {
        let mut out = Set::default();
        let mut at = 0usize;
        let mut acc = [0u8; FP];
        out.prefix.push(acc);
        for p in paths {
            while old.paths.get(at).is_some_and(|o| o < p) {
                at += 1;
            }
            let h = match (old.paths.get(at), old.hashes.get(at)) {
                (Some(o), Some(h)) if o == p => *h,
                _ => hash(p),
            };
            acc = xor(&acc, &h);
            out.paths.push(p.clone());
            out.hashes.push(h);
            out.prefix.push(acc);
        }
        out
    }

    pub(crate) fn len(&self) -> usize {
        self.paths.len()
    }

    /// The whole set's fingerprint, in hex: what `sum` carries.
    pub(crate) fn sum(&self) -> String {
        hex::encode(&self.fp(0, self.len()))
    }

    fn fp(&self, i: usize, j: usize) -> Fp {
        match (self.prefix.get(i), self.prefix.get(j)) {
            (Some(a), Some(b)) => xor(a, b),
            _ => [0u8; FP],
        }
    }

    /// Where a range starts and ends in the set.
    fn bounds(&self, lo: &str, hi: Option<&str>) -> (usize, usize) {
        let i = self.paths.partition_point(|p| p.as_str() < lo);
        let j = match hi {
            Some(h) => self.paths.partition_point(|p| p.as_str() < h),
            None => self.len(),
        };
        (i, j.max(i))
    }

    fn slice(&self, i: usize, j: usize) -> &[String] {
        self.paths.get(i..j).unwrap_or_default()
    }
}

/// What one range of a message says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// Its fingerprint and count.
    Fp(Fp, usize),
    /// Every path the sender holds in it.
    Paths(Vec<String>),
}

/// One range of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) lo: String,
    pub(crate) hi: Option<String>,
    pub(crate) what: What,
}

/// The shortest start of `next` that sorts after `prev`: a bound between them.
fn between(prev: &str, next: &str) -> String {
    for (at, c) in next.char_indices() {
        let end = at + c.len_utf8();
        let cut = next.get(..end).unwrap_or(next);
        if cut > prev {
            return cut.to_string();
        }
    }
    next.to_string()
}

/// A range as this end holds it: its list when small, else split in [`BRANCH`] by its own paths.
fn split(set: &Set, lo: &str, hi: Option<&str>) -> Vec<Part> {
    let (i, j) = set.bounds(lo, hi);
    let n = j - i;
    if n <= SMALL {
        return vec![Part {
            lo: lo.to_string(),
            hi: hi.map(str::to_string),
            what: What::Paths(set.slice(i, j).to_vec()),
        }];
    }
    let starts: Vec<usize> = (0..=BRANCH).map(|b| i + n * b / BRANCH).collect();
    let mut out = Vec::with_capacity(BRANCH);
    let mut from = lo.to_string();
    for w in starts.windows(2) {
        let &[s, e] = w else { continue };
        let to = if e == j {
            hi.map(str::to_string)
        } else {
            match (set.paths.get(e - 1), set.paths.get(e)) {
                (Some(p), Some(q)) => Some(between(p, q)),
                _ => hi.map(str::to_string),
            }
        };
        out.push(Part {
            lo: from.clone(),
            hi: to.clone(),
            what: What::Fp(set.fp(s, e), e - s),
        });
        from = to.unwrap_or_default();
    }
    out
}

/// The first message: the whole set, as this end holds it.
pub(crate) fn start(set: &Set) -> Vec<Part> {
    split(set, "", None)
}

/// What answering a message comes to.
#[derive(Default, Debug)]
pub(crate) struct Answer {
    /// Ranges to send back.
    pub(crate) parts: Vec<Part>,
    /// Paths this end holds that the other lacks.
    pub(crate) give: Vec<String>,
    /// Paths the other holds that this end lacks.
    pub(crate) lack: Vec<String>,
}

/// Answers a message's ranges from this end's set.
pub(crate) fn answer(set: &Set, incoming: &[Part]) -> Answer {
    let mut out = Answer::default();
    for part in incoming {
        let hi = part.hi.as_deref();
        let (i, j) = set.bounds(&part.lo, hi);
        match &part.what {
            What::Fp(fp, n) => {
                if (set.fp(i, j), j - i) != (*fp, *n) {
                    out.parts.extend(split(set, &part.lo, hi));
                }
            }
            What::Paths(theirs) => {
                let mine = set.slice(i, j);
                let inside = |p: &String| {
                    p.as_str() >= part.lo.as_str() && hi.is_none_or(|h| p.as_str() < h)
                };
                out.give.extend(
                    mine.iter()
                        .filter(|p| theirs.binary_search(p).is_err())
                        .cloned(),
                );
                out.lack.extend(
                    theirs
                        .iter()
                        .filter(|p| inside(p) && mine.binary_search(p).is_err())
                        .cloned(),
                );
            }
        }
    }
    out
}

/// Messages carrying ranges, each at most [`MAX_PARTS`]; a range that starts where the one before ends
/// leaves its start out.
pub(crate) fn encode(parts: &[Part]) -> Vec<Json> {
    parts
        .chunks(MAX_PARTS)
        .map(|chunk| {
            let mut prev: Option<&Option<String>> = None;
            let items: Vec<Json> = chunk
                .iter()
                .map(|p| {
                    let mut m = serde_json::Map::new();
                    if prev.is_none_or(|h| h.as_deref() != Some(p.lo.as_str())) {
                        m.insert("l".into(), json!(p.lo));
                    }
                    m.insert("h".into(), json!(p.hi));
                    match &p.what {
                        What::Fp(fp, n) => {
                            m.insert("f".into(), json!(hex::encode(fp)));
                            m.insert("n".into(), json!(n));
                        }
                        What::Paths(paths) => {
                            m.insert("p".into(), json!(paths));
                        }
                    }
                    prev = Some(&p.hi);
                    Json::Object(m)
                })
                .collect();
            json!({ "op": "ranges", "parts": items })
        })
        .collect()
}

/// A message's ranges, refused when it has more than [`MAX_PARTS`], a list longer than [`SMALL`], or a
/// part that isn't one.
pub(crate) fn decode(msg: &Json) -> Result<Vec<Part>> {
    let bad = || Error::new("a ranges message that isn't one");
    let items = msg.get("parts").and_then(Json::as_array).ok_or_else(bad)?;
    if items.len() > MAX_PARTS {
        return Err(Error::new("a ranges message with too many ranges"));
    }
    let mut out = Vec::with_capacity(items.len());
    let mut prev: Option<String> = Some(String::new());
    for it in items {
        let lo = match it.get("l") {
            Some(l) => l.as_str().ok_or_else(bad)?.to_string(),
            None => prev.clone().ok_or_else(bad)?,
        };
        let hi = match it.get("h") {
            None | Some(Json::Null) => None,
            Some(h) => Some(h.as_str().ok_or_else(bad)?.to_string()),
        };
        let what = if let Some(paths) = it.get("p") {
            let paths: Vec<String> = paths
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .map(|p| p.as_str().map(str::to_string).ok_or_else(bad))
                .collect::<Result<_>>()?;
            if paths.len() > SMALL || paths.windows(2).any(|w| matches!(w, [a, b] if a >= b)) {
                return Err(Error::new("a range's list too long or out of order"));
            }
            What::Paths(paths)
        } else {
            let fp: Fp = it
                .get("f")
                .and_then(Json::as_str)
                .and_then(hex::decode)
                .and_then(|b| b.try_into().ok())
                .ok_or_else(bad)?;
            let n = it
                .get("n")
                .and_then(Json::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(bad)?;
            What::Fp(fp, n)
        };
        prev.clone_from(&hi);
        out.push(Part { lo, hi, what });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;
    use std::collections::BTreeSet;

    fn paths(n: usize, salt: &str) -> BTreeSet<String> {
        (0..n)
            .map(|i| {
                let h = |x: &str| hex::encode(&hash(&format!("{salt}{i}{x}")));
                format!("events/01{}{}", h("0"), h("1"))
            })
            .collect()
    }

    /// Runs a reconciliation between two sets to its end: what each learns it lacks, and the bytes of
    /// the messages, in all and the most in one.
    fn reconcile(
        a: &BTreeSet<String>,
        b: &BTreeSet<String>,
    ) -> (Vec<String>, Vec<String>, usize, usize) {
        let (sa, sb) = (Set::new(a, &Set::default()), Set::new(b, &Set::default()));
        let (mut a_lacks, mut b_lacks) = (Vec::new(), Vec::new());
        let (mut bytes, mut most) = (0usize, 0usize);
        let mut msgs = encode(&start(&sa));
        let mut to_b = true;
        let mut rounds = 0;
        while !msgs.is_empty() {
            rounds += 1;
            assert!(rounds < 64, "it doesn't end");
            let mut parts = Vec::new();
            for m in &msgs {
                let size = m.to_string().len();
                bytes += size;
                most = most.max(size);
                parts.extend(decode(m).unwrap());
            }
            let (set, lacks, gives) = if to_b {
                (&sb, &mut b_lacks, &mut a_lacks)
            } else {
                (&sa, &mut a_lacks, &mut b_lacks)
            };
            let ans = answer(set, &parts);
            lacks.extend(ans.lack);
            gives.extend(ans.give);
            msgs = encode(&ans.parts);
            to_b = !to_b;
        }
        a_lacks.sort();
        b_lacks.sort();
        a_lacks.dedup();
        b_lacks.dedup();
        (a_lacks, b_lacks, bytes, most)
    }

    #[test]
    fn a_pair_that_differs_by_a_few_exchanges_a_few_kilobytes() {
        let common = paths(50_000, "c");
        for k in [1usize, 3, 10, 100] {
            let only_a = paths(k, "a");
            let only_b = paths(k, "b");
            let a: BTreeSet<String> = common.union(&only_a).cloned().collect();
            let b: BTreeSet<String> = common.union(&only_b).cloned().collect();
            let (a_lacks, b_lacks, bytes, _) = reconcile(&a, &b);
            assert_eq!(a_lacks, only_b.iter().cloned().collect::<Vec<_>>());
            assert_eq!(b_lacks, only_a.iter().cloned().collect::<Vec<_>>());
            let list: usize = a.iter().map(|p| p.len() + 3).sum();
            println!("k={k}: {bytes} bytes, against {list} for one whole list");
            // A few KiB for each path one side lacks, at most; the whole list is 3.8 MB.
            assert!(bytes < 6 * 1024 * 2 * k + 4096, "k={k}: {bytes} bytes");
        }
    }

    #[test]
    fn sets_far_apart_still_agree_in_messages_within_bounds() {
        let a = paths(30_000, "a");
        let b: BTreeSet<String> = paths(5_000, "a").union(&paths(20, "x")).cloned().collect();
        let (a_lacks, b_lacks, _, most) = reconcile(&a, &b);
        assert_eq!(a_lacks.len(), 20);
        assert_eq!(b_lacks.len(), 25_000);
        assert!(most < 1024 * 1024, "{most}");
        let (none_a, none_b, bytes, _) = reconcile(&a, &a);
        assert!(none_a.is_empty() && none_b.is_empty());
        assert!(bytes < 2048, "{bytes}");
        let empty = BTreeSet::new();
        let (got, _, _, _) = reconcile(&empty, &b);
        assert_eq!(got.len(), b.len());
    }

    #[test]
    fn a_message_out_of_bounds_is_refused() {
        let long: Vec<String> = (0..=SMALL).map(|i| format!("events/{i:03}")).collect();
        let m = json!({ "op": "ranges", "parts": [{ "l": "", "h": null, "p": long }] });
        assert!(decode(&m).is_err());
        let m = json!({ "op": "ranges", "parts": [{ "l": "", "h": null, "p": ["b", "a"] }] });
        assert!(decode(&m).is_err());
        let many: Vec<Json> = (0..=MAX_PARTS)
            .map(|_| json!({ "l": "", "h": null, "f": "00".repeat(16), "n": 0 }))
            .collect();
        assert!(decode(&json!({ "op": "ranges", "parts": many })).is_err());
        assert!(decode(&json!({ "op": "ranges", "parts": [{ "h": 3 }] })).is_err());
        assert_eq!(between("events/0a", "events/0b5"), "events/0b");
        assert_eq!(between("events/0a", "events/0a1"), "events/0a1");
    }
}
