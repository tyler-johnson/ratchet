//! Writes `vectors/events.json`: genesis, events and cases to refuse, with real signatures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::Value;
use kernel::{Digest, Genesis, Ledger};
use sim::{Draft, Signer, cap, share, unshare};
use std::fmt::Write as _;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

fn main() {
    let all = || vec![cap(("", ""), ("", ""))];
    let seat = |n| share(&Signer::new(n).public(), all(), true, None);
    let genesis_bytes = sim::genesis(&[("ada", seat(100)), ("ben", seat(101))]);
    let genesis = Genesis::read(&genesis_bytes).unwrap();
    let mut ledger = Ledger::new(genesis.clone());
    let id_of = |name: &[u8]| kernel::genesis::seat_id(&genesis.id, name);
    let (ada, ben) = (id_of(b"ada"), id_of(b"ben"));
    let mut rows = Vec::new();
    let mut add = |signer: u64, under, seq, prev, seen: Vec<Digest>, kind, body: Value| {
        let draft = Draft {
            ledger: genesis.id,
            kind,
            under,
            seq,
            prev,
            seen,
            body,
            time: 1000 + rows.len() as i64,
        };
        let wire = draft.wire(&Signer::new(signer));
        let id = ledger.admit(&wire).unwrap();
        assert_eq!(id, draft.id());
        rows.push(format!(
            "  {{\"kind\":\"{kind}\",\"id\":\"{}\",\"wire\":\"{}\"}}",
            hex(id.as_bytes()),
            hex(&wire)
        ));
        id
    };
    let session = |n| share(&Signer::new(n).public(), all(), true, Some(1000));
    let laptop = share(&Signer::new(1).public(), all(), true, None);
    let a0 = add(100, ada, 0, None, vec![], "share", laptop);
    let a1 = add(1, a0, 0, None, vec![], "share", session(2));
    let a2 = add(1, a0, 1, Some(a1), vec![], "share", session(3));
    let note = |n| Value::Text(format!("note {n}"));
    let s0 = add(2, a1, 0, None, vec![], "x/note", note(0));
    let s1 = add(2, a1, 1, Some(s0), vec![a2], "x/note", note(1));
    let t0 = add(3, a2, 0, None, vec![s0, s1], "x/note", note(2));
    let b0 = add(101, ben, 0, None, vec![t0, a0], "x/note", Value::Null);
    let honor = [(a1, s0)];
    add(
        100,
        ada,
        1,
        Some(a0),
        vec![b0],
        "unshare",
        unshare(&a1, &honor),
    );
    let unknown = Value::Array(vec![Value::Int(-7), Value::Bytes(vec![0, 255])]);
    add(101, ben, 1, Some(b0), vec![], "x/anything", unknown);
    let refuse: Vec<String> = [
        vec![0x18, 0x17],
        vec![0xa2, 0x01, 0xf6, 0x01, 0xf6],
        vec![0xa2, 0x02, 0xf6, 0x01, 0xf6],
        vec![0x9f, 0x01, 0xff],
        vec![0xf9, 0x3c, 0x00],
        vec![0xc0, 0x00],
        vec![0x61, 0xff],
        vec![0x00, 0x00],
        vec![0x3b, 0x80, 0, 0, 0, 0, 0, 0, 0],
    ]
    .iter()
    .map(|b: &Vec<u8>| format!("\"{}\"", hex(b)))
    .collect();
    println!(
        "{{\"genesis\":{{\"id\":\"{}\",\"bytes\":\"{}\"}},\n\"seats\":{{\"ada\":\"{}\",\"ben\":\"{}\"}},\n\"events\":[\n{}\n],\n\"not-cbor\":[{}]}}",
        hex(genesis.id.as_bytes()),
        hex(&genesis_bytes),
        hex(ada.as_bytes()),
        hex(ben.as_bytes()),
        rows.join(",\n"),
        refuse.join(",")
    );
}
