//! One encoding for every value, and nothing else is read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Error, MAX_DEPTH, Map, Value, decode, encode};
use sim::Rng;

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let pair = |p: &[u8]| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap();
    digits.chunks(2).map(pair).collect()
}

/// From RFC 8949 appendix A, where this protocol allows the value.
#[test]
fn published_encodings() {
    let text = |t: &str| Value::Text(t.into());
    let ints = |n: std::ops::RangeInclusive<i64>| Value::Array(n.map(Value::Int).collect());
    for (bytes, value) in [
        ("00", Value::Int(0)),
        ("17", Value::Int(23)),
        ("1818", Value::Int(24)),
        ("18ff", Value::Int(255)),
        ("190100", Value::Int(256)),
        ("1903e8", Value::Int(1000)),
        ("19ffff", Value::Int(65535)),
        ("1a00010000", Value::Int(65536)),
        ("1a000f4240", Value::Int(1_000_000)),
        ("1affffffff", Value::Int(4_294_967_295)),
        ("1b0000000100000000", Value::Int(4_294_967_296)),
        ("1b000000e8d4a51000", Value::Int(1_000_000_000_000)),
        ("1b7fffffffffffffff", Value::Int(i64::MAX)),
        ("20", Value::Int(-1)),
        ("3863", Value::Int(-100)),
        ("3903e7", Value::Int(-1000)),
        ("3b7fffffffffffffff", Value::Int(i64::MIN)),
        ("f4", Value::Bool(false)),
        ("f5", Value::Bool(true)),
        ("f6", Value::Null),
        ("40", Value::Bytes(vec![])),
        ("4401020304", Value::Bytes(vec![1, 2, 3, 4])),
        ("60", text("")),
        ("6449455446", text("IETF")),
        ("62c3bc", text("\u{fc}")),
        ("64f0908591", text("\u{10151}")),
        ("80", Value::Array(vec![])),
        ("83010203", ints(1..=3)),
        (
            "98190102030405060708090a0b0c0d0e0f101112131415161718181819",
            ints(1..=25),
        ),
        ("a0", Value::Map(Map::new())),
    ] {
        assert_eq!(decode(&hex(bytes)), Ok(value.clone()), "{bytes}");
        assert_eq!(encode(&value), hex(bytes), "{bytes}");
    }
    // Maps sort by their keys' encodings: integers, then byte strings, then text, short before long.
    let mut map = Map::new();
    for key in [
        text("b"),
        Value::Bytes(vec![0, 0]),
        Value::Int(-1),
        Value::Bytes(vec![9]),
        Value::Int(100),
        text("aa"),
        Value::Int(9),
    ] {
        assert!(map.insert(key, Value::Null));
    }
    assert!(!map.insert(Value::Int(9), Value::Int(1)));
    assert!(!map.insert(Value::Null, Value::Int(1)));
    let bytes = hex("a7 09f6 1864f6 20f6 4109f6 420000f6 6162f6 626161f6");
    assert_eq!(encode(&Value::Map(map.clone())), bytes);
    assert_eq!(decode(&bytes), Ok(Value::Map(map.clone())));
    assert_eq!((map.len(), map.is_empty()), (7, false));
    assert!(Map::new().is_empty());
    assert_eq!(map.take(100), Some(Value::Null));
    assert_eq!(map.take(100), None);
}

#[test]
fn anything_else_is_refused() {
    for (bytes, error) in [
        ("", Error::Truncated),
        ("18", Error::Truncated),
        ("420", Error::Truncated),
        ("4201", Error::Truncated),
        ("8201", Error::Truncated),
        ("a101", Error::Truncated),
        ("5b7fffffffffffffff00", Error::Truncated),
        ("9b7fffffffffffffff00", Error::Truncated),
        ("bb7fffffffffffffff00f6", Error::Truncated),
        ("0000", Error::Trailing),
        ("1817", Error::NotShortest),
        ("1900ff", Error::NotShortest),
        ("1a0000ffff", Error::NotShortest),
        ("1b00000000ffffffff", Error::NotShortest),
        ("3817", Error::NotShortest),
        ("580100", Error::NotShortest),
        ("7801 61", Error::NotShortest),
        ("980100", Error::NotShortest),
        ("b80100f6", Error::NotShortest),
        ("1c", Error::BadLength),
        ("1f", Error::BadLength),
        ("5f4101ff", Error::BadLength),
        ("7f6161ff", Error::BadLength),
        ("9f01ff", Error::BadLength),
        ("bf01f6ff", Error::BadLength),
        ("1b8000000000000000", Error::IntRange),
        ("3b8000000000000000", Error::IntRange),
        ("c000", Error::Forbidden),
        ("d81800", Error::Forbidden),
        ("f0", Error::Forbidden),
        ("f7", Error::Forbidden),
        ("f818", Error::Forbidden),
        ("f93c00", Error::Forbidden),
        ("fa47c35000", Error::Forbidden),
        ("fb3ff199999999999a", Error::Forbidden),
        ("ff", Error::Forbidden),
        ("61ff", Error::NotUtf8),
        ("62c080", Error::NotUtf8),
        ("63eda080", Error::NotUtf8),
        ("a201f601f6", Error::KeyOrder),
        ("a202f601f6", Error::KeyOrder),
        ("a220f600f6", Error::KeyOrder),
        ("a2420000f64109f6", Error::KeyOrder),
        ("a1f6f6", Error::KeyType),
        ("a18000", Error::KeyType),
        ("a1a000", Error::KeyType),
    ] {
        let text: String = bytes.chars().filter(|c| !c.is_whitespace()).collect();
        let text = if text.len() % 2 == 1 {
            &text[..2]
        } else {
            &text
        };
        assert_eq!(decode(&hex(text)), Err(error), "{bytes}: {error}");
        assert!(error.to_string().len() > 5, "{error:?} says what it is");
    }
    let nested = |n: usize| [vec![0x81; n], vec![0xf6]].concat();
    assert!(decode(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(decode(&nested(MAX_DEPTH + 1)), Err(Error::TooDeep));
    let maps = |n: usize| [[0xa1, 0x00].repeat(n), vec![0xf6]].concat();
    assert!(decode(&maps(MAX_DEPTH)).is_ok());
    assert_eq!(decode(&maps(MAX_DEPTH + 1)), Err(Error::TooDeep));
    // Bytes that would overflow the stack if depth were checked late.
    assert_eq!(decode(&vec![0x81; 1 << 20]), Err(Error::TooDeep));
}

fn random(rng: &mut Rng, depth: usize) -> Value {
    let int = |rng: &mut Rng| {
        let shift = rng.below(64);
        (rng.word() >> shift).cast_signed() * if rng.below(2) == 0 { 1 } else { -1 }
    };
    let string =
        |rng: &mut Rng| -> Vec<u8> { (0..rng.below(30)).map(|_| rng.word() as u8).collect() };
    match rng.below(if depth < 4 { 8 } else { 6 }) {
        0 | 1 => Value::Int(int(rng)),
        2 => Value::Bytes(string(rng)),
        3 => Value::Text(String::from_utf8_lossy(&string(rng)).into_owned()),
        4 => Value::Bool(rng.below(2) == 0),
        5 => Value::Null,
        6 => Value::Array((0..rng.below(6)).map(|_| random(rng, depth + 1)).collect()),
        _ => {
            let mut map = Map::new();
            for _ in 0..rng.below(6) {
                let key = match rng.below(3) {
                    0 => Value::Int(int(rng)),
                    1 => Value::Bytes(string(rng)),
                    _ => Value::Text(rng.below(50).to_string()),
                };
                map.insert(key, random(rng, depth + 1));
            }
            Value::Map(map)
        }
    }
}

#[test]
fn every_value_has_one_encoding() {
    let mut rng = Rng::new(1);
    let (mut changed, mut accepted) = (0, 0);
    for _ in 0..20_000 {
        let value = random(&mut rng, 0);
        let mut bytes = encode(&value);
        assert_eq!(decode(&bytes), Ok(value));
        // Damage the bytes. Whatever is still accepted must be its own one encoding.
        for _ in 0..8 {
            let at = rng.below(bytes.len());
            match rng.below(4) {
                0 => bytes[at] = rng.word() as u8,
                1 => bytes[at] ^= 1 << rng.below(8),
                2 => bytes.insert(at, rng.word() as u8),
                _ if bytes.len() > 1 => {
                    bytes.remove(at);
                }
                _ => {}
            }
            changed += 1;
            if let Ok(value) = decode(&bytes) {
                accepted += 1;
                assert_eq!(encode(&value), bytes);
            }
        }
    }
    println!("{changed} damaged, {accepted} still values");
    assert!(accepted > 1000);
}
