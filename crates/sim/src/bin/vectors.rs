//! Writes `vectors/events.json`: genesis, events and cases to refuse, with real signatures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Value, encode};
use kernel::id::{ENTRY, OBLIGATION};
use kernel::{Digest, Genesis, Ledger, Manifest, Root};
use sim::make::fields;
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
    // Two kernel versions, the first in force by its entry, and `main` judged by one judge's verdict.
    let main_rule = Value::Array(vec![
        Value::Int(8),
        Value::Array(vec![Value::Bytes(Vec::new()), Value::Null]),
        Value::Int(1),
        sim::approvals(1),
        Value::Int(1),
    ]);
    let entry = |name: &str, content: Value| (name.to_string(), encode(&content));
    let entries = vec![
        entry("commons/main", fields([])),
        entry("kernel", Value::Int(1)),
        entry("root/ada", fields([])),
        entry("root/ben", fields([])),
        entry("rule/charter", sim::approvals(1)),
        entry("rule/main", main_rule.clone()),
        entry("seat/ada", seat(100)),
        entry("seat/ben", seat(101)),
    ];
    let genesis_bytes = sim::genesis_listing(&entries, vec![Value::Int(1), Value::Int(2)]);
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
    let a_last = add(
        100,
        ada,
        1,
        Some(a0),
        vec![b0],
        "unshare",
        unshare(&a1, &honor),
    );
    let unknown = Value::Array(vec![Value::Int(-7), Value::Bytes(vec![0, 255])]);
    let b_last = add(101, ben, 1, Some(b0), vec![], "x/anything", unknown);
    // Judging: a proposal with its own obligation, another added by a key, evidence with slices of the
    // proposed version, a vouch, a waiver and a set-aside.
    let name = |n: &str| Value::Bytes(n.as_bytes().to_vec());
    let list = Value::Array;
    let definition = |from: &str, to: Option<&str>, more: Vec<(i64, Value)>| {
        let mut parts = vec![
            (0, name("main")),
            (1, name(from)),
            (2, to.map_or(Value::Null, name)),
            (3, list(vec![name("test")])),
        ];
        parts.extend(more);
        fields(parts)
    };
    let test = definition("", None, vec![(5, Value::Int(2)), (6, Value::Int(1))]);
    let test_id = Digest::of(OBLIGATION, &encode(&test));
    let set = [("a", 1u8), ("dir/b", 2), ("dir/c", 3)];
    let change = set
        .iter()
        .map(|(n, v)| list(vec![name(n), Value::Null, Digest::of(ENTRY, &[*v]).value()]))
        .collect();
    let proposal = fields([
        (0, name("main")),
        (1, Manifest::new().root(Root::Full).value()),
        (2, list(change)),
        (4, list(vec![test])),
    ]);
    let p = add(
        100,
        ada,
        2,
        Some(a_last),
        vec![b_last],
        "proposal",
        proposal,
    );
    let narrow = definition("a", Some("b"), vec![]);
    let o = add(
        100,
        ada,
        3,
        Some(p),
        vec![],
        "obligation",
        fields([(0, p.value()), (1, narrow)]),
    );
    let made: Manifest = set
        .iter()
        .map(|(n, v)| (n.as_bytes().to_vec(), Digest::of(ENTRY, &[*v])))
        .collect();
    let slice = |from: &str, to: &str, view: Root| {
        let range = kernel::scope::Range::new(from.into(), Some(to.into())).unwrap();
        let v = if view == Root::Names { 1 } else { 0 };
        list(vec![
            Value::Null,
            name(from),
            name(to),
            Value::Int(v),
            made.restrict(&range).root(view).value(),
        ])
    };
    let at = fields([(0, p.value()), (1, genesis.id.value())]);
    let evidence = fields([
        (0, test_id.value()),
        (1, Value::Int(0)),
        (2, name("test")),
        (3, at),
        (
            4,
            list(vec![
                slice("dir/", "dir0", Root::Names),
                slice("a", "a\0", Root::Full),
            ]),
        ),
    ]);
    let e = add(101, ben, 2, Some(b_last), vec![o], "evidence", evidence);
    let v = add(
        100,
        ada,
        4,
        Some(o),
        vec![],
        "vouch",
        fields([(0, ben.value())]),
    );
    let ruling = |action: &str, target: Vec<Value>| {
        fields([
            (0, name(action)),
            (1, list(target)),
            (2, Digest::of("why", b"").value()),
        ])
    };
    let waive = ruling("waive", vec![Value::Int(2), p.value(), test_id.value()]);
    add(100, ada, 5, Some(v), vec![e], "ruling", waive);
    let aside = ruling("set-aside", vec![Value::Int(3), e.value()]);
    let x = add(101, ben, 3, Some(e), vec![], "ruling", aside);
    // A verdict: the proposal onto genesis, under main's rule and version 1, closed for want of approval.
    let verdict = fields([
        (0, p.value()),
        (1, genesis.id.value()),
        (2, Digest::of(ENTRY, &encode(&main_rule)).value()),
        (3, Value::Int(1)),
        (4, Value::Int(1)),
    ]);
    add(101, ben, 4, Some(x), vec![], "verdict", verdict);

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
