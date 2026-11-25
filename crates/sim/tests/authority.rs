//! The kernel against levels computed by a Python model and its oracle, which share no code with it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::Value;
use kernel::{Authority, Digest, Genesis, Ledger, Level, Refused};
use serde::Deserialize;
use sim::{Draft, Rng, Signer};
use std::collections::BTreeMap;

type Span = (u8, u8);

#[derive(Deserialize)]
struct World {
    seats: BTreeMap<String, Vec<(Span, Span)>>,
    events: Vec<Ev>,
    refused: Vec<String>,
    levels: BTreeMap<String, u8>,
    views: Vec<View>,
}

#[derive(Deserialize)]
struct View {
    head: String,
    levels: BTreeMap<String, u8>,
}

#[derive(Deserialize)]
struct Ev {
    id: String,
    kind: String,
    under: String,
    seq: i64,
    prev: Option<String>,
    seen: Vec<String>,
    caps: Vec<(Span, Span)>,
    of: Option<String>,
    honor: BTreeMap<String, String>,
    max: Option<i64>,
    may: bool,
}

fn letter(n: u8) -> String {
    char::from(b'a' + n).to_string()
}

fn cap(((a, b), (n, m)): (Span, Span)) -> Value {
    let action = |n| format!("rule/{}", letter(n));
    sim::cap((&action(a), &action(b)), (&letter(n), &letter(m)))
}

fn level(n: u8) -> Level {
    [Level::None, Level::Closing, Level::Full][usize::from(n)]
}

/// Each event's name and wire bytes.
type Wires = Vec<(String, Vec<u8>)>;

/// A world's events, signed for real. Returns its ledger's genesis, and each event's id and wire bytes.
fn build(world: &World) -> (Genesis, BTreeMap<String, Digest>, Wires) {
    let mut keys: BTreeMap<String, Signer> = BTreeMap::new();
    let mut seats = Vec::new();
    for (n, (name, caps)) in world.seats.iter().enumerate() {
        let signer = Signer::new(1000 + n as u64);
        let caps = caps.iter().copied().map(cap).collect();
        seats.push((
            name.as_str(),
            sim::share(&signer.public(), caps, true, None),
        ));
        keys.insert(name.clone(), signer);
    }
    let genesis = Genesis::read(&sim::genesis(&seats)).unwrap();
    let mut ids: BTreeMap<String, Digest> = world
        .seats
        .keys()
        .map(|name| {
            (
                name.clone(),
                kernel::genesis::seat_id(&genesis.id, name.as_bytes()),
            )
        })
        .collect();
    let stranger = Signer::new(5);
    let mut wires = Vec::new();
    for (n, e) in world.events.iter().enumerate() {
        let signer = Signer::new(n as u64);
        let (kind, body) = match e.kind.as_str() {
            "share" => {
                let caps = e.caps.iter().copied().map(cap).collect();
                ("share", sim::share(&signer.public(), caps, e.may, e.max))
            }
            "unshare" => {
                let honor: Vec<_> = e.honor.iter().map(|(g, h)| (ids[g], ids[h])).collect();
                (
                    "unshare",
                    sim::unshare(&ids[e.of.as_ref().unwrap()], &honor),
                )
            }
            _ => ("ruling", ruling(e.caps[0])),
        };
        let draft = Draft {
            ledger: genesis.id,
            kind,
            under: ids[&e.under],
            seq: e.seq,
            prev: e.prev.as_ref().map(|p| ids[p]),
            seen: e.seen.iter().map(|s| ids[s]).collect(),
            body,
            time: n as i64,
        };
        ids.insert(e.id.clone(), draft.id());
        wires.push((
            e.id.clone(),
            draft.wire(keys.get(&e.under).unwrap_or(&stranger)),
        ));
        keys.insert(e.id.clone(), signer);
    }
    (genesis, ids, wires)
}

fn ruling(((a, _), (n, m)): (Span, Span)) -> Value {
    let bytes = |t: &str| Value::Bytes(t.as_bytes().to_vec());
    let region = vec![
        Value::Int(1),
        bytes("main"),
        bytes(&letter(n)),
        bytes(&letter(m)),
    ];
    sim::make::fields([
        (0, bytes(&letter(a))),
        (1, Value::Array(region)),
        (2, Digest::of("reason", b"").value()),
    ])
}

fn check(world: &World, n: usize, rng: &mut Rng) -> usize {
    let (genesis, ids, wires) = build(world);
    let mut ledger = Ledger::new(genesis.clone());
    for (name, wire) in &wires {
        let admitted = ledger.admit(wire);
        let refused = world.refused.contains(name);
        assert_eq!(admitted.is_err(), refused, "world {n} {name}: {admitted:?}");
    }
    let everything = ledger.everything();
    let authority = Authority::new(&ledger, &everything);
    for (name, expected) in &world.levels {
        let found = authority.level(&ids[name]);
        assert_eq!(found, Some(level(*expected)), "world {n} {name}");
    }
    for view in &world.views {
        let reach = ledger.reach(&[ids[&view.head]]).unwrap();
        assert_eq!(reach.len(), view.levels.len(), "world {n} {}", view.head);
        let authority = Authority::new(&ledger, &reach);
        for (name, expected) in &view.levels {
            let found = authority.level(&ids[name]);
            assert_eq!(
                found,
                Some(level(*expected)),
                "world {n} {}: {name}",
                view.head
            );
        }
        for name in world
            .levels
            .keys()
            .filter(|e| !view.levels.contains_key(*e))
        {
            assert_eq!(authority.level(&ids[name]), None);
        }
    }
    // The order events arrive in changes nothing.
    let mut waiting = wires;
    rng.shuffle(&mut waiting);
    let mut other = Ledger::new(genesis);
    loop {
        let before = waiting.len();
        waiting.retain(|(_, wire)| match other.admit(wire) {
            Ok(_) | Err(Refused::NotAnEvent(_)) => false,
            Err(Refused::Missing(missing)) => {
                assert!(!missing.is_empty());
                true
            }
        });
        if waiting.len() == before {
            break;
        }
    }
    assert_eq!(other.len(), ledger.len());
    let everything = other.everything();
    let authority = Authority::new(&other, &everything);
    for (name, expected) in &world.levels {
        assert_eq!(authority.level(&ids[name]), Some(level(*expected)));
    }
    world.levels.len() + world.views.iter().map(|v| v.levels.len()).sum::<usize>()
}

#[test]
fn levels_match_the_model() {
    // WORLDS names a larger file made the same way: `research/authority/vectors.py`.
    let path = std::env::var("WORLDS").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/authority.json").into()
    });
    let worlds: Vec<World> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut rng = Rng::new(3);
    let checked: usize = worlds
        .iter()
        .enumerate()
        .map(|(n, world)| check(world, n, &mut rng))
        .sum();
    println!("{} worlds, {checked} levels", worlds.len());
    assert!(checked > 1000);
}
