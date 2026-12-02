//! A proof's bytes (§7): the map, its question and its answer, written in one encoding and read strictly.

use super::{Answer, Bound, First, Judgment, MAX_ANCHORS, Question, Said, Side, Status, VERSION};
use crate::cbor::{self, Map, Value};
use crate::id::Digest;
use crate::scope::{Cap, Range};
use crate::view::Level;
use std::collections::BTreeSet;

fn ids<'a>(ids: impl IntoIterator<Item = &'a Digest>) -> Value {
    Value::Array(ids.into_iter().map(Digest::value).collect())
}

fn int(n: u64) -> Value {
    i64::try_from(n).map_or(Value::Null, Value::Int)
}

fn or_null<T>(value: Option<T>, f: impl FnOnce(T) -> Value) -> Value {
    value.map_or(Value::Null, f)
}

fn status(code: Status) -> Value {
    Value::Int(match code {
        Status::Matched => 0,
        Status::Unmatched => 1,
        Status::Uncertified => 2,
    })
}

fn level(level: Level) -> Value {
    Value::Int(match level {
        Level::None => 0,
        Level::Closing => 1,
        Level::Full => 2,
    })
}

fn range(range: &Range) -> [Value; 2] {
    let to = range
        .to()
        .map_or(Value::Null, |to| Value::Bytes(to.to_vec()));
    [Value::Bytes(range.from().to_vec()), to]
}

/// A capability as the grant lists it.
fn cap(cap: &Cap) -> Value {
    let [action, action_to] = range(&cap.actions);
    let [name, name_to] = range(&cap.names);
    let commons = or_null(cap.commons.clone(), Value::Bytes);
    Value::Array(vec![action, action_to, commons, name, name_to])
}

impl Bound {
    fn value(&self, id: &Digest) -> Value {
        let code = |s: Option<u8>| or_null(s, |s| Value::Int(i64::from(s)));
        Value::Array(vec![
            id.value(),
            code(self.state),
            code(self.bare),
            ids(&self.mark),
        ])
    }
}

impl Judgment {
    fn value(&self) -> Value {
        let obligations = self.obligations.iter().map(|(id, b)| b.value(id));
        Value::Array(vec![
            Value::Bool(self.open),
            or_null(self.bare, Value::Bool),
            ids(&self.mark),
            Value::Array(obligations.collect()),
            ids(&self.certificate),
            or_null(self.bare_certificate.as_ref(), ids),
        ])
    }
}

fn judgment(judged: Option<&Judgment>) -> Value {
    or_null(judged, Judgment::value)
}

impl Side {
    fn value(&self) -> Value {
        match self {
            Side::Stands(judged) => Value::Array(vec![
                Value::Int(0),
                Value::Null,
                Value::Bool(false),
                judged.value(),
            ]),
            Side::Landed {
                by,
                settled,
                judgment,
            } => Value::Array(vec![
                Value::Int(1),
                by.value(),
                Value::Bool(*settled),
                judgment.value(),
            ]),
        }
    }
}

impl Said {
    fn value(&self) -> Value {
        match self {
            Said::Status {
                status: st,
                bare,
                settled,
                on_chain,
                reports,
                marks,
            } => {
                let row = |(id, f): (&Digest, &First)| {
                    Value::Array(vec![
                        id.value(),
                        or_null(f.proposal, |p| p.value()),
                        judgment(f.own.as_ref()),
                        judgment(f.again.as_ref()),
                        judgment(f.last.as_ref()),
                    ])
                };
                Value::Array(vec![
                    status(*st),
                    or_null(*bare, status),
                    Value::Bool(*settled),
                    Value::Bool(*on_chain),
                    Value::Array(reports.iter().map(row).collect()),
                    ids(marks),
                ])
            }
            Said::Decision { ruled, bare, marks } => Value::Array(vec![
                ruled.value(),
                or_null(bare.as_deref(), Side::value),
                ids(marks),
            ]),
            Said::Truth(truth, judged) => {
                Value::Array(vec![Value::Bool(*truth), judgment(judged.as_ref())])
            }
            Said::Permits(permits, judged, bare) => Value::Array(vec![
                Value::Bool(*permits),
                judgment(judged.as_ref()),
                or_null(*bare, Value::Bool),
            ]),
            Said::Level(with, bare) => Value::Array(vec![level(*with), or_null(*bare, level)]),
            Said::Standing(stands, caps, bare) => Value::Array(vec![
                Value::Bool(*stands),
                Value::Array(caps.iter().map(cap).collect()),
                or_null(*bare, Value::Bool),
            ]),
            Said::In(here) => Value::Bool(*here),
        }
    }
}

impl Answer {
    /// As a CBOR value: `[line, version, result, bare version / null, line's marks]`.
    pub fn value(&self) -> Value {
        Value::Array(vec![
            self.line.value(),
            int(self.version),
            self.said.value(),
            or_null(self.bare_version, int),
            ids(&self.line_marks),
        ])
    }
}

impl Question {
    /// As a CBOR value (§7).
    pub fn value(&self) -> Value {
        let form = |k: i64, rest: Vec<Value>| Value::Array([vec![Value::Int(k)], rest].concat());
        match self {
            Question::Status { commons, block } => {
                form(0, vec![Value::Bytes(commons.clone()), block.value()])
            }
            Question::Decision(id) => form(1, vec![id.value()]),
            Question::Truth(id) => form(2, vec![id.value()]),
            Question::Permits(p, g) => form(3, vec![p.value(), g.value()]),
            Question::Level(id) => form(4, vec![id.value()]),
            Question::Standing(g) => form(5, vec![g.value()]),
            Question::In(id) => form(6, vec![id.value()]),
        }
    }

    /// Reads one of §7's seven forms, every id a digest of a hash the kernel knows. Question 7 is
    /// reserved for the strength report, and isn't one.
    pub fn read(value: Value) -> Option<Self> {
        let Value::Array(parts) = value else {
            return None;
        };
        let mut parts = parts.into_iter();
        let Some(Value::Int(form)) = parts.next() else {
            return None;
        };
        let rest: Vec<Value> = parts.collect();
        let digest = |v: &Value| match v {
            Value::Bytes(b) => Digest::from_bytes(b),
            _ => None,
        };
        let question = match (form, rest.as_slice()) {
            (0, [Value::Bytes(commons), block]) => Question::Status {
                commons: commons.clone(),
                block: digest(block)?,
            },
            (1, [id]) => Question::Decision(digest(id)?),
            (2, [id]) => Question::Truth(digest(id)?),
            (3, [p, g]) => Question::Permits(digest(p)?, digest(g)?),
            (4, [id]) => Question::Level(digest(id)?),
            (5, [g]) => Question::Standing(digest(g)?),
            (6, [id]) => Question::In(digest(id)?),
            _ => return None,
        };
        Some(question)
    }
}

/// A proof as step 1 reads it: every part of its form, each event split but not yet read.
pub(crate) struct Read {
    pub(crate) genesis: Vec<u8>,
    pub(crate) anchors: Vec<Digest>,
    /// Each event's body and signature, as carried.
    pub(crate) events: Vec<(Vec<u8>, Vec<u8>)>,
    pub(crate) question: Question,
    /// The answer as carried: its encoding, which strict reading makes the one it has.
    pub(crate) answer: Vec<u8>,
    pub(crate) base: Option<Vec<Digest>>,
}

/// A list of 1 to `most` digests, rising as byte strings, none twice.
fn rising_ids(value: Value, most: usize) -> Option<Vec<Digest>> {
    let Value::Array(items) = value else {
        return None;
    };
    let read: Option<Vec<Digest>> = items
        .iter()
        .map(|v| match v {
            Value::Bytes(b) => Digest::from_bytes(b),
            _ => None,
        })
        .collect();
    let read = read?;
    let fits = !read.is_empty() && read.len() <= most;
    (fits && read.windows(2).all(|w| matches!(w, [a, b] if a < b))).then_some(read)
}

/// Step 1: a map with exactly keys 0 to 5, and maybe 6; key 0 is 1; genesis as bytes; anchors 1 to 64 and
/// a base, if any, non-empty, each rising and none twice; every event `[1, bytes, bytes]`; the question one
/// of the seven forms; the answer an array of five. `None` is `malformed`.
pub(crate) fn read(bytes: &[u8]) -> Option<Read> {
    let Value::Map(mut map) = cbor::decode(bytes).ok()? else {
        return None;
    };
    let mut take = |key: i64| map.take(key);
    let (version, genesis, anchors, events, question, answer) =
        (take(0)?, take(1)?, take(2)?, take(3)?, take(4)?, take(5)?);
    let base = take(6);
    if !map.is_empty() || version != Value::Int(VERSION) {
        return None;
    }
    let Value::Bytes(genesis) = genesis else {
        return None;
    };
    let anchors = rising_ids(anchors, MAX_ANCHORS)?;
    let base = match base {
        Some(base) => Some(rising_ids(base, usize::MAX)?),
        None => None,
    };
    let Value::Array(events) = events else {
        return None;
    };
    let event = |value: Value| match value {
        Value::Array(parts) => match <[Value; 3]>::try_from(parts) {
            Ok(
                [
                    Value::Int(crate::event::WIRE_EVENT),
                    Value::Bytes(body),
                    Value::Bytes(sig),
                ],
            ) => Some((body, sig)),
            _ => None,
        },
        _ => None,
    };
    let events: Vec<(Vec<u8>, Vec<u8>)> = events.into_iter().map(event).collect::<Option<_>>()?;
    let question = Question::read(question)?;
    if !matches!(&answer, Value::Array(parts) if parts.len() == 5) {
        return None;
    }
    Some(Read {
        genesis,
        anchors,
        events,
        question,
        answer: cbor::encode(&answer),
        base,
    })
}

/// A proof's bytes: genesis, the anchors, the events carried as they are on the wire, rising by id, the
/// question and its answer, and the base, if any.
pub(crate) fn write(
    genesis: &[u8],
    anchors: &BTreeSet<Digest>,
    events: &[(Digest, Value)],
    question: &Question,
    answer: &Answer,
    base: Option<&BTreeSet<Digest>>,
) -> Vec<u8> {
    let mut map = Map::new();
    let mut put = |key: i64, value: Value| map.insert(Value::Int(key), value);
    put(0, Value::Int(VERSION));
    put(1, Value::Bytes(genesis.to_vec()));
    put(2, ids(anchors));
    put(
        3,
        Value::Array(events.iter().map(|(_, w)| w.clone()).collect()),
    );
    put(4, question.value());
    put(5, answer.value());
    if let Some(base) = base {
        put(6, ids(base));
    }
    cbor::encode(&Value::Map(map))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::{Question, VERSION, read};
    use crate::cbor::{Map, Value, encode};
    use crate::id::Digest;

    fn d(n: u8) -> Digest {
        Digest::of("test", &[n])
    }

    fn ids(n: u8) -> Value {
        let mut all: Vec<Digest> = (0..n).map(d).collect();
        all.sort();
        Value::Array(all.iter().map(Digest::value).collect())
    }

    fn event() -> Value {
        Value::Array(vec![
            Value::Int(1),
            Value::Bytes(b"body".to_vec()),
            Value::Bytes(vec![0; 64]),
        ])
    }

    fn answer() -> Value {
        Value::Array(vec![Value::Null; 5])
    }

    /// Entries of a proof's map to replace, `None` dropping one.
    type Changes = Vec<(i64, Option<Value>)>;

    /// A proof's map with these entries in place of the well-formed ones.
    fn proof(changes: &[(i64, Option<Value>)]) -> Vec<u8> {
        let mut parts: Vec<(i64, Value)> = vec![
            (0, Value::Int(VERSION)),
            (1, Value::Bytes(b"genesis".to_vec())),
            (2, ids(2)),
            (3, Value::Array(vec![event()])),
            (4, Question::In(d(0)).value()),
            (5, answer()),
        ];
        for (k, v) in changes {
            parts.retain(|(key, _)| key != k);
            if let Some(v) = v {
                parts.push((*k, v.clone()));
            }
        }
        let mut map = Map::new();
        for (k, v) in parts {
            assert!(map.insert(Value::Int(k), v));
        }
        encode(&Value::Map(map))
    }

    #[test]
    fn every_question_reads_back_as_written() {
        let all = [
            Question::Status {
                commons: b"main".to_vec(),
                block: d(1),
            },
            Question::Decision(d(2)),
            Question::Truth(d(3)),
            Question::Permits(d(4), d(5)),
            Question::Level(d(6)),
            Question::Standing(d(7)),
            Question::In(d(8)),
        ];
        for q in all {
            assert_eq!(Question::read(q.value()), Some(q));
        }
    }

    #[test]
    fn a_proof_of_the_form_reads() {
        let read = read(&proof(&[])).unwrap();
        assert_eq!(read.anchors.len(), 2);
        assert_eq!(read.events.len(), 1);
        assert_eq!(read.answer, encode(&answer()));
        assert!(read.base.is_none());
        assert!(super::read(&proof(&[(6, Some(ids(3)))])).is_some());
        assert!(super::read(&proof(&[(2, Some(ids(64)))])).is_some());
        assert!(super::read(&proof(&[(3, Some(Value::Array(vec![])))])).is_some());
    }

    #[test]
    fn every_other_form_is_malformed() {
        let digest = |n: u8| d(n).value();
        let not_digest = Value::Bytes(vec![1; 32]);
        let other_hash = Value::Bytes([vec![2], vec![0; 32]].concat());
        let q = |parts: Vec<Value>| Some(Value::Array(parts));
        let malformed: Vec<(&str, Changes)> = vec![
            ("another version", vec![(0, Some(Value::Int(VERSION + 1)))]),
            (
                "version 1, before reports had three judgments",
                vec![(0, Some(Value::Int(1)))],
            ),
            ("no version", vec![(0, None)]),
            ("no answer", vec![(5, None)]),
            ("a key 7", vec![(7, Some(Value::Null))]),
            ("genesis as text", vec![(1, Some(Value::Text("g".into())))]),
            ("no anchors", vec![(2, Some(Value::Array(vec![])))]),
            ("65 anchors", vec![(2, Some(ids(65)))]),
            ("anchors falling", {
                let Value::Array(mut a) = ids(2) else {
                    panic!()
                };
                a.reverse();
                vec![(2, Some(Value::Array(a)))]
            }),
            ("an anchor twice", vec![(2, q(vec![digest(1), digest(1)]))]),
            (
                "an anchor not a digest",
                vec![(2, q(vec![not_digest.clone()]))],
            ),
            (
                "an anchor of a hash not known",
                vec![(2, q(vec![other_hash.clone()]))],
            ),
            ("an empty base", vec![(6, Some(Value::Array(vec![])))]),
            (
                "a base not rising",
                vec![(6, q(vec![digest(1), digest(1)]))],
            ),
            ("events not a list", vec![(3, Some(event()))]),
            (
                "an event of type 0",
                vec![(
                    3,
                    q(vec![Value::Array(vec![
                        Value::Int(0),
                        Value::Bytes(vec![]),
                        Value::Bytes(vec![]),
                    ])]),
                )],
            ),
            (
                "an event of two parts",
                vec![(
                    3,
                    q(vec![Value::Array(vec![
                        Value::Int(1),
                        Value::Bytes(vec![]),
                    ])]),
                )],
            ),
            (
                "a signature as text",
                vec![(
                    3,
                    q(vec![Value::Array(vec![
                        Value::Int(1),
                        Value::Bytes(vec![]),
                        Value::Text("s".into()),
                    ])]),
                )],
            ),
            (
                "question 7, reserved",
                vec![(4, q(vec![Value::Int(7), digest(1)]))],
            ),
            ("question 7 alone", vec![(4, q(vec![Value::Int(7)]))]),
            (
                "a status's commons as text",
                vec![(
                    4,
                    q(vec![Value::Int(0), Value::Text("main".into()), digest(1)]),
                )],
            ),
            (
                "a status's block not a digest",
                vec![(
                    4,
                    q(vec![
                        Value::Int(0),
                        Value::Bytes(b"main".to_vec()),
                        not_digest.clone(),
                    ]),
                )],
            ),
            (
                "a seat not a digest",
                vec![(4, q(vec![Value::Int(5), not_digest.clone()]))],
            ),
            (
                "permits with one id",
                vec![(4, q(vec![Value::Int(3), digest(1)]))],
            ),
            (
                "in with two ids",
                vec![(4, q(vec![Value::Int(6), digest(1), digest(2)]))],
            ),
            ("an answer of four", vec![(5, q(vec![Value::Null; 4]))]),
            ("an answer not a list", vec![(5, Some(Value::Null))]),
        ];
        for (what, changes) in malformed {
            assert!(read(&proof(&changes)).is_none(), "{what}");
        }
        // Not one encoding: a key's integer written long.
        let mut long = proof(&[]);
        assert_eq!(long[0], 0xa6);
        long.splice(1..2, [0x18, 0x00]);
        assert!(read(&long).is_none(), "an integer not in its shortest form");
        assert!(read(b"").is_none());
        assert!(read(&encode(&Value::Array(vec![]))).is_none(), "not a map");
    }
}
