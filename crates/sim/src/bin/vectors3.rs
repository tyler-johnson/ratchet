//! Writes `vectors/v3/events.json`: kernel version 3's share bytes, with real signatures. A genesis listing
//! versions 1 to 3, version 3 in force; a share listing an obligation, a share below it listing another; a
//! proposal under the second; evidence toward each, defined only by the shares; and a waiver. Then share
//! bodies that aren't one: a standing definition, an empty list, a list on a ledger that lists only 1 and 2,
//! and a definition whose question names a hash no kernel knows (formats §2, §4, §8, P284, P289).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::{Value, encode};
use kernel::id::{ENTRY, OBLIGATION};
use kernel::ledger::Why;
use kernel::{Digest, Genesis, Ledger, Manifest, Refused, Root};
use sim::make::fields;
use sim::{Draft, Signer, cap, share, share_obliging};
use std::fmt::Write as _;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

fn name(n: &str) -> Value {
    Value::Bytes(n.as_bytes().to_vec())
}

/// An obligation on main's names from `from` to `to`, of one kind, standing if asked.
fn definition(from: &str, to: &str, kind: &str, standing: bool) -> Value {
    let mut parts = vec![
        (0, name("main")),
        (1, name(from)),
        (2, name(to)),
        (3, Value::Array(vec![name(kind)])),
    ];
    if standing {
        parts.push((9, Value::Bool(true)));
    }
    fields(parts)
}

fn ledger_of(versions: &[i64]) -> (Vec<u8>, Genesis) {
    let all = || vec![cap(("", ""), ("", ""))];
    let seat = |n| share(&Signer::new(n).public(), all(), true, None);
    let met_and_one = Value::Array(vec![
        Value::Int(0),
        Value::Array(vec![Value::Array(vec![Value::Int(2)]), sim::approvals(1)]),
    ]);
    let entry = |name: &str, content: Value| (name.to_string(), encode(&content));
    let mut entries = vec![
        entry("commons/main", fields([])),
        entry("root/ada", fields([])),
        entry("root/ben", fields([])),
        entry("rule/charter", sim::approvals(1)),
        entry("rule/main", met_and_one),
        entry("seat/ada", seat(100)),
        entry("seat/ben", seat(101)),
    ];
    if versions.contains(&3) {
        entries.insert(1, entry("kernel", Value::Int(3)));
    }
    let listed = versions.iter().map(|v| Value::Int(*v)).collect();
    let bytes = sim::genesis_listing(&entries, listed);
    let genesis = Genesis::read(&bytes).unwrap();
    (bytes, genesis)
}

fn main() {
    let all = || vec![cap(("", ""), ("", ""))];
    let (genesis_bytes, genesis) = ledger_of(&[1, 2, 3]);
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
            time: 2000 + rows.len() as i64,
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
    let tests = definition("a", "z", "test", false);
    let review = definition("b", "b\0", "review", false);
    let (t, u) = (
        Digest::of(OBLIGATION, &encode(&tests)),
        Digest::of(OBLIGATION, &encode(&review)),
    );
    // Ada shares to an intent's agent, listing T; the agent shares on to a session, listing U.
    let agent = share_obliging(&Signer::new(1).public(), all(), true, None, vec![tests]);
    let s0 = add(100, ada, 0, None, vec![], "share", agent);
    let session = share_obliging(&Signer::new(2).public(), all(), false, None, vec![review]);
    let s1 = add(1, s0, 0, None, vec![], "share", session);
    let change = Value::Array(vec![Value::Array(vec![
        name("b"),
        Value::Null,
        Digest::of(ENTRY, &[1]).value(),
    ])]);
    let proposal = fields([
        (0, name("main")),
        (1, Manifest::new().root(Root::Full).value()),
        (2, change),
    ]);
    let p = add(2, s1, 0, None, vec![], "proposal", proposal);
    let at = || fields([(0, p.value()), (1, genesis.id.value())]);
    let pass = |id: Digest, kind: &str| {
        fields([
            (0, id.value()),
            (1, Value::Int(0)),
            (2, name(kind)),
            (3, at()),
            (4, Value::Array(vec![])),
        ])
    };
    let e = add(101, ben, 0, None, vec![p], "evidence", pass(t, "test"));
    let waive = fields([
        (0, name("waive")),
        (1, Value::Array(vec![Value::Int(2), p.value(), u.value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let w = add(101, ben, 1, Some(e), vec![], "ruling", waive);
    let approve = fields([
        (0, name("approve")),
        (1, Value::Array(vec![Value::Int(0), p.value()])),
        (2, Digest::of("why", b"").value()),
    ]);
    let last = add(101, ben, 2, Some(w), vec![], "ruling", approve);
    let judged = ledger.reach(&[last]).unwrap().judge(&p).unwrap();
    assert!(judged.states.contains_key(&t) && judged.states.contains_key(&u));
    assert!(judged.open, "T met, U waived, one approval");

    // Share bodies that aren't one: each refused as `bytes` (check 1).
    let mut refused = Vec::new();
    let (old_bytes, old_genesis) = ledger_of(&[1, 2]);
    let mut unknown_hash = vec![2u8];
    unknown_hash.extend([0u8; 32]);
    let Value::Map(mut asked) = definition("a", "z", "test", false) else {
        unreachable!("a definition is a map")
    };
    asked.insert(Value::Int(10), Value::Bytes(unknown_hash));
    // CBOR's true and false are no integers: `apart` written as true, and a floor's view as false (formats §8).
    let Value::Map(mut apart_true) = definition("a", "z", "test", false) else {
        unreachable!("a definition is a map")
    };
    apart_true.insert(Value::Int(6), Value::Bool(true));
    let Value::Map(mut view_false) = definition("a", "z", "test", false) else {
        unreachable!("a definition is a map")
    };
    view_false.insert(
        Value::Int(7),
        Value::Array(vec![Value::Bytes(b"src".to_vec())]),
    );
    let floor = vec![
        Value::Null,
        Value::Bytes(b"a".to_vec()),
        Value::Bytes(b"z".to_vec()),
        Value::Bool(false),
    ];
    view_false.insert(Value::Int(8), Value::Array(vec![Value::Array(floor)]));
    let cases: [(&str, Value, &Genesis); 6] = [
        (
            "standing",
            share_obliging(
                &Signer::new(3).public(),
                all(),
                false,
                None,
                vec![definition("a", "z", "test", true)],
            ),
            &genesis,
        ),
        (
            "empty",
            share_obliging(&Signer::new(4).public(), all(), false, None, vec![]),
            &genesis,
        ),
        (
            "versions",
            share_obliging(
                &Signer::new(5).public(),
                all(),
                false,
                None,
                vec![definition("a", "z", "test", false)],
            ),
            &old_genesis,
        ),
        (
            "question",
            share_obliging(
                &Signer::new(6).public(),
                all(),
                false,
                None,
                vec![Value::Map(asked)],
            ),
            &genesis,
        ),
        (
            "apart",
            share_obliging(
                &Signer::new(7).public(),
                all(),
                false,
                None,
                vec![Value::Map(apart_true)],
            ),
            &genesis,
        ),
        (
            "view",
            share_obliging(
                &Signer::new(8).public(),
                all(),
                false,
                None,
                vec![Value::Map(view_false)],
            ),
            &genesis,
        ),
    ];
    for (why, body, on) in cases {
        let mut l = Ledger::new(on.clone());
        let ada = kernel::genesis::seat_id(&on.id, b"ada");
        let draft = Draft {
            ledger: on.id,
            kind: "share",
            under: ada,
            seq: 0,
            prev: None,
            seen: vec![],
            body,
            time: 3000,
        };
        let wire = draft.wire(&Signer::new(100));
        assert_eq!(
            l.admit(&wire),
            Err(Refused::NotAnEvent(Why::Bytes)),
            "{why}"
        );
        let genesis_hex = if on.id == genesis.id { "" } else { "old" };
        refused.push(format!(
            "  {{\"why\":\"{why}\",\"genesis\":\"{genesis_hex}\",\"wire\":\"{}\"}}",
            hex(&wire)
        ));
    }
    println!(
        "{{\"genesis\":{{\"id\":\"{}\",\"bytes\":\"{}\"}},\n\"old\":{{\"id\":\"{}\",\"bytes\":\"{}\"}},\n\"seats\":{{\"ada\":\"{}\",\"ben\":\"{}\"}},\n\"events\":[\n{}\n],\n\"refused\":[\n{}\n]}}",
        hex(genesis.id.as_bytes()),
        hex(&genesis_bytes),
        hex(old_genesis.id.as_bytes()),
        hex(&old_bytes),
        hex(ada.as_bytes()),
        hex(ben.as_bytes()),
        rows.join(",\n"),
        refused.join(",\n")
    );
}
