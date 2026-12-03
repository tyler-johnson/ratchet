//! Kept checks (formats §3, Kept checks; decisions P290 to P298): admitting with a check of the signature
//! made apart, or with a keyed record of one, gives exactly the ledger admitting each event gives, over
//! generated worlds, in several orders, with what waits, and whatever checks and records are given, forged
//! ones among them. Scenarios A760 to A768, A772, A775 and A798.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use kernel::cbor::Value;
use kernel::id::EVENT;
use kernel::ledger::Why;
use kernel::{Bounds, Digest, Event, Genesis, Ledger, Offered, Record, Refused, Secret, Verified};
use sim::Rng;
use sim::dump::{self, Features};
use sim::world::{self, World};
use sim::{Draft, Signer, cap, share};
use std::collections::BTreeMap;

const SECRET: [u8; 32] = [11; 32];
const OTHER_SECRET: [u8; 32] = [12; 32];
/// A key that is no grant's.
const EVIL: u64 = 4242;

fn id_of(wire: &[u8]) -> Option<Digest> {
    Event::open(wire).map(|(body, _)| Digest::of(EVENT, &body))
}

/// The same body, signed by another key: a forged copy of the same id.
fn forged(wire: &[u8]) -> Option<Vec<u8>> {
    let (body, _) = Event::open(wire)?;
    Some(Event::seal(&body, &Signer::new(EVIL).sign(&body)))
}

/// Everything a ledger holds and says, but what waits: its own text, with the waiting set's left out, and
/// the copies that wait, which a check given with them doesn't change.
fn state(ledger: &Ledger) -> (String, Vec<kernel::Waiting>) {
    let text = format!("{ledger:?}");
    let held = text
        .split(", pool: ")
        .next()
        .unwrap_or_default()
        .to_string();
    (held, ledger.waiting().cloned().collect())
}

/// What a caller gives with each wire: nothing, or a check.
type Give<'a> = dyn FnMut(&[u8]) -> Option<Verified> + 'a;

/// Offers every wire in an order, draining after each offer that makes a drain due, and once at the end;
/// every answer, in order.
fn offer_all(ledger: &mut Ledger, wires: &[&[u8]], give: &mut Give) -> Vec<String> {
    let mut out = Vec::new();
    for (n, wire) in wires.iter().enumerate() {
        let answer = match give(wire) {
            Some(v) => ledger.offer_verified(wire, b"a", n as u64, &v),
            None => ledger.offer(wire, b"a", n as u64),
        };
        out.push(format!("{answer:?}"));
        if ledger.drain_due() {
            out.push(format!("{:?}", ledger.drain()));
        }
    }
    out.push(format!("{:?}", ledger.drain()));
    out
}

/// Admits every wire in an order with `admit` or `admit_verified`, retrying what is missing until nothing
/// more is admitted; every answer, in order.
fn admit_all(ledger: &mut Ledger, wires: &[&[u8]], give: &mut Give) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest: Vec<&[u8]> = wires.to_vec();
    loop {
        let mut next = Vec::new();
        for wire in &rest {
            let answer = match give(wire) {
                Some(v) => ledger.admit_verified(wire, &v),
                None => ledger.admit(wire),
            };
            if matches!(answer, Err(Refused::Missing(_))) {
                next.push(*wire);
            }
            out.push(format!("{answer:?}"));
        }
        if next.len() == rest.len() {
            return out;
        }
        rest = next;
    }
}

/// A ledger for a world, holding nothing yet, with no bounds.
fn fresh(world: &World) -> Ledger {
    let mut l = dump::ledger(world, world.lacking.as_deref());
    l.set_bounds(Bounds::NONE);
    l
}

/// Every wire of a world in three orders, with a forged copy of every fourth event beside it: as made, each
/// forged copy after its honest one; in an order where each comes after what it names, before it; shuffled.
fn orders(world: &World, rng: &mut Rng) -> Vec<Vec<Vec<u8>>> {
    let offered = dump::read(world);
    let forgeries: Vec<Vec<u8>> = world
        .wires
        .iter()
        .step_by(4)
        .filter_map(|w| forged(w))
        .collect();
    // Each forged copy right after the honest one, or before it, or anywhere.
    let all = |order: Vec<usize>, before: bool| {
        let mut out: Vec<Vec<u8>> = Vec::new();
        for i in order {
            let mine = (i % 4 == 0).then(|| forged(&world.wires[i])).flatten();
            if before {
                out.extend(mine.clone());
            }
            out.push(world.wires[i].clone());
            if !before {
                out.extend(mine);
            }
        }
        out
    };
    let mut shuffled: Vec<Vec<u8>> = world.wires.iter().cloned().chain(forgeries).collect();
    rng.shuffle(&mut shuffled);
    vec![
        all((0..offered.len()).collect(), false),
        all(dump::topological(&offered, rng), true),
        shuffled,
    ]
}

/// The keys of every grant of a ledger that holds a world: what a caller checking signatures apart, on
/// several threads, would find for each event, here read off a ledger admitted plainly.
fn keys(full: &Ledger, wires: &[Vec<u8>]) -> BTreeMap<Digest, kernel::PublicKey> {
    let mut out = BTreeMap::new();
    for wire in wires {
        let Some(e) = Event::open(wire).and_then(|(body, _)| Event::read(&body)) else {
            continue;
        };
        if let Some(g) = full.grant(&e.under) {
            out.insert(e.under, g.key);
        }
    }
    out
}

/// P290, P291: on generated worlds, in three orders, offered and drained or admitted and retried, a ledger
/// given records of every event a first one admitted, checks made apart for each, or every kind of wrong
/// check, answers everything as one given none, and holds the same: the same events, grants, judgments and
/// waiting copies, and the same dump.
#[test]
fn kept_checks_give_the_ledger_plain_admission_gives() {
    let secret = Secret::new(&SECRET);
    let other = Secret::new(&OTHER_SECRET);
    let mut used = 0usize;
    for seed in 1..=6 {
        let world = world::generate(seed, 260);
        let mut rng = Rng::new(seed);
        for (n, order) in orders(&world, &mut rng).into_iter().enumerate() {
            let wires: Vec<&[u8]> = order.iter().map(Vec::as_slice).collect();
            let mut plain = fresh(&world);
            let want = offer_all(&mut plain, &wires, &mut |_| None);
            let records: BTreeMap<Digest, Record> = wires
                .iter()
                .filter_map(|w| id_of(w))
                .filter_map(|id| Some((id, plain.record_of(&id, &secret)?)))
                .collect();
            let keys = keys(&plain, &order);
            let grant_key = |wire: &[u8]| {
                let e = Event::open(wire).and_then(|(body, _)| Event::read(&body))?;
                keys.get(&e.under).copied()
            };
            // Records of what the first ledger admitted.
            let mut kept = fresh(&world);
            let got = offer_all(&mut kept, &wires, &mut |w| {
                let r = records.get(&id_of(w)?)?;
                used += 1;
                Some(Verified::recorded(&secret, *r))
            });
            assert_eq!(want, got, "seed {seed}, order {n}: records");
            assert!(
                state(&plain) == state(&kept),
                "seed {seed}, order {n}: records"
            );
            // Checks made apart, with each event's grant's key.
            let mut apart = fresh(&world);
            let got = offer_all(&mut apart, &wires, &mut |w| {
                Verified::check(w, &grant_key(w)?)
            });
            assert_eq!(want, got, "seed {seed}, order {n}: checks");
            assert!(
                state(&plain) == state(&apart),
                "seed {seed}, order {n}: checks"
            );
            // Wrong ones: a record under another secret, of another event, of random bytes; a check under
            // a key that is no grant's, of another event; and records of forged copies' own checks.
            let ids: Vec<Digest> = records.keys().copied().collect();
            let mut wrong_rng = Rng::new(seed ^ 0x77);
            let mut wrong = fresh(&world);
            let got = offer_all(&mut wrong, &wires, &mut |w| {
                let id = id_of(w)?;
                Some(match wrong_rng.below(6) {
                    0 => Verified::recorded(&other, *records.get(&id)?),
                    1 => Verified::recorded(
                        &secret,
                        *records.get(ids.get(wrong_rng.below(ids.len()))?)?,
                    ),
                    2 => {
                        let mut bytes = [0u8; 32];
                        bytes[..8].copy_from_slice(&wrong_rng.word().to_be_bytes());
                        Verified::recorded(&secret, Record::from_bytes(bytes))
                    }
                    3 => Verified::check(w, &Signer::new(EVIL).public())?,
                    4 => {
                        let o = order.get(wrong_rng.below(order.len()))?;
                        Verified::check(o, &grant_key(o)?)?
                    }
                    _ => {
                        let mine = Verified::check(w, &Signer::new(EVIL).public())?;
                        Verified::recorded(&secret, mine.record(&secret)?)
                    }
                })
            });
            assert_eq!(want, got, "seed {seed}, order {n}: wrong checks");
            assert!(
                state(&plain) == state(&wrong),
                "seed {seed}, order {n}: wrong checks"
            );
            // Admitted one at a time, retrying, rather than offered.
            let mut a = fresh(&world);
            let mut b = fresh(&world);
            let want = admit_all(&mut a, &wires, &mut |_| None);
            let got = admit_all(&mut b, &wires, &mut |w| {
                Some(Verified::recorded(&secret, *records.get(&id_of(w)?)?))
            });
            assert_eq!(want, got, "seed {seed}, order {n}: admitted");
            assert!(state(&a) == state(&b), "seed {seed}, order {n}: admitted");
            // Everything a kernel's public API says about the world.
            let offered = dump::read(&world);
            let text = |l: &mut Ledger| dump::dump(&world, &offered, l, &mut Features::new());
            assert_eq!(
                text(&mut plain),
                text(&mut kept),
                "seed {seed}, order {n}: dump"
            );
        }
    }
    assert!(used > 1000, "records were given: {used}");
}

// The scenarios: a small ledger of two seats.

const SEAT: u64 = 100;
const OTHER: u64 = 102;

fn bench() -> (Ledger, Digest, Digest) {
    let all = vec![cap(("", ""), ("", ""))];
    let a = share(&Signer::new(SEAT).public(), all.clone(), true, None);
    let b = share(&Signer::new(OTHER).public(), all, true, None);
    let genesis = Genesis::read(&sim::genesis(&[("a", a), ("b", b)])).unwrap();
    let seats = genesis.seats();
    (Ledger::new(genesis), seats[0].1, seats[1].1)
}

fn note(l: &Ledger, under: Digest, seq: i64, prev: Option<Digest>, text: &str) -> Draft {
    Draft {
        ledger: l.genesis().id,
        kind: "note",
        under,
        seq,
        prev,
        seen: vec![],
        body: Value::Text(text.into()),
        time: seq,
    }
}

/// A760: a check of a forged copy under the forger's own key is a true check, of the wrong key: trying
/// passes it over and finds the signature bad.
#[test]
fn a_check_under_another_key_is_passed_over() {
    let (mut l, a, _) = bench();
    let d = note(&l, a, 0, None, "x");
    let evil = d.wire(&Signer::new(EVIL));
    let check = Verified::check(&evil, &Signer::new(EVIL).public()).unwrap();
    assert_eq!(
        l.admit_verified(&evil, &check),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    assert!(l.is_empty());
}

/// A761: a record of an honest copy names its signature, so it stands for no forged copy of the same id.
#[test]
fn a_record_stands_for_one_signature() {
    let secret = Secret::new(&SECRET);
    let (mut l, a, _) = bench();
    let d = note(&l, a, 0, None, "x");
    let honest = d.wire(&Signer::new(SEAT));
    let evil = d.wire(&Signer::new(EVIL));
    let mut first = l.clone();
    first.admit(&honest).unwrap();
    let record = first.record_of(&d.id(), &secret).unwrap();
    let given = Verified::recorded(&secret, record);
    assert_eq!(
        l.admit_verified(&evil, &given),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    assert_eq!(l.admit_verified(&honest, &given), Ok(d.id()));
}

/// A762: a record made under one secret is nothing under another, and a record of an event of another
/// ledger, the same text under the same key, is of another id.
#[test]
fn records_are_of_one_secret_and_one_ledger() {
    let secret = Secret::new(&SECRET);
    let (mut l, a, _) = bench();
    // Another genesis, its seat under the same key.
    let all = vec![cap(("", ""), ("", ""))];
    let g2 = Genesis::read(&sim::genesis(&[(
        "a",
        share(&Signer::new(SEAT).public(), all, true, None),
    )]))
    .unwrap();
    let a2 = g2.seats()[0].1;
    let mut l2 = Ledger::new(g2);
    let there = note(&l2, a2, 0, None, "x");
    l2.admit(&there.wire(&Signer::new(SEAT))).unwrap();
    let theirs = l2.record_of(&there.id(), &secret).unwrap();
    let here = note(&l, a, 0, None, "x");
    // Forged here, with their record: the record's id is theirs.
    let forged = here.wire(&Signer::new(EVIL));
    assert_eq!(
        l.admit_verified(&forged, &Verified::recorded(&secret, theirs)),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    // Their bytes here are of another ledger, whatever is given.
    assert_eq!(
        l.admit_verified(
            &there.wire(&Signer::new(SEAT)),
            &Verified::recorded(&secret, theirs)
        ),
        Err(Refused::NotAnEvent(Why::Ledger))
    );
    // Under another secret, a record of an honest copy only costs the check.
    let mut first = l.clone();
    let honest = here.wire(&Signer::new(SEAT));
    first.admit(&honest).unwrap();
    let mine = first.record_of(&here.id(), &secret).unwrap();
    let other = Secret::new(&OTHER_SECRET);
    assert_eq!(
        l.admit_verified(&forged, &Verified::recorded(&other, mine)),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    assert_eq!(
        l.admit_verified(&honest, &Verified::recorded(&other, mine)),
        Ok(here.id())
    );
}

/// A763: a check given with a copy that waits stays with it: a forged copy offered with its own key's
/// check, before its grant is held, waits as any copy does and is refused once the grant is; the honest
/// copy, offered with a record, is admitted by the drain, as plain offers give.
#[test]
fn a_waiting_copy_keeps_its_check() {
    let secret = Secret::new(&SECRET);
    let (base, a, _) = bench();
    let mut l = base.clone();
    // A share, and an event under it.
    let share_key = Signer::new(300);
    let all = vec![cap(("", ""), ("", ""))];
    let s = Draft {
        ledger: l.genesis().id,
        kind: "share",
        under: a,
        seq: 0,
        prev: None,
        seen: vec![],
        body: share(&share_key.public(), all, false, None),
        time: 0,
    };
    let under = note(&l, s.id(), 0, None, "y");
    let honest = under.wire(&share_key);
    let evil = under.wire(&Signer::new(EVIL));
    // A first run, plainly, for the record.
    let mut first = base.clone();
    first.admit(&s.wire(&Signer::new(SEAT))).unwrap();
    first.admit(&honest).unwrap();
    let record = first.record_of(&under.id(), &secret).unwrap();
    let evil_check = Verified::check(&evil, &Signer::new(EVIL).public()).unwrap();
    assert_eq!(
        l.offer_verified(&evil, b"p", 0, &evil_check),
        Offered::Waiting(vec![s.id()])
    );
    assert_eq!(
        l.offer_verified(&honest, b"p", 1, &Verified::recorded(&secret, record)),
        Offered::Waiting(vec![s.id()])
    );
    assert_eq!(
        l.offer(&s.wire(&Signer::new(SEAT)), b"p", 2),
        Offered::Admitted(s.id())
    );
    let drained = l.drain();
    assert_eq!(drained.admitted, vec![under.id()]);
    assert_eq!(drained.refused.len(), 1);
    assert_eq!(drained.refused[0].0.wire, evil);
    assert_eq!(drained.refused[0].1, Refused::NotAnEvent(Why::Signature));
    assert_eq!(l.wire(&under.id()), Some(honest.as_slice()));
}

/// A764: a ledger rebuilt with records takes what waits in the old one, checks and all (§3, Move), and
/// drains as the old one would.
#[test]
fn a_rebuilt_ledger_takes_what_waits_with_its_checks() {
    let secret = Secret::new(&SECRET);
    let (base, a, b) = bench();
    let x = note(&base, b, 0, None, "x");
    let y = Draft {
        seen: vec![x.id()],
        ..note(&base, a, 0, None, "y")
    };
    let first_x = x.wire(&Signer::new(OTHER));
    let first_y = y.wire(&Signer::new(SEAT));
    let mut first = base.clone();
    first.admit(&first_x).unwrap();
    first.admit(&first_y).unwrap();
    let rx = first.record_of(&x.id(), &secret).unwrap();
    let ry = first.record_of(&y.id(), &secret).unwrap();
    // The old ledger: y waits for x, with its record.
    let mut old = base.clone();
    assert_eq!(
        old.offer_verified(&first_y, b"p", 0, &Verified::recorded(&secret, ry)),
        Offered::Waiting(vec![x.id()])
    );
    // Rebuilt from a store that now holds x, admitted with its record, and takes what waits.
    let mut rebuilt = base.clone();
    assert_eq!(
        rebuilt.admit_verified(&first_x, &Verified::recorded(&secret, rx)),
        Ok(x.id())
    );
    assert!(rebuilt.take_waiting(&mut old));
    assert_eq!(rebuilt.drain().admitted, vec![y.id()]);
    // As the old one drains, given x plainly.
    let mut plain = base.clone();
    plain.offer(&first_y, b"p", 0);
    plain.admit(&first_x).unwrap();
    plain.drain();
    assert!(state(&plain) == state(&rebuilt));
}

/// A765: a record is of an event the ledger admitted, and of nothing else: none for an id not held, or
/// for a copy refused.
#[test]
fn records_only_of_events_admitted() {
    let secret = Secret::new(&SECRET);
    let (mut l, a, _) = bench();
    let d = note(&l, a, 0, None, "x");
    assert_eq!(
        l.admit(&d.wire(&Signer::new(EVIL))),
        Err(Refused::NotAnEvent(Why::Signature))
    );
    assert!(l.record_of(&d.id(), &secret).is_none());
    assert!(l.verified(&d.id()).is_none());
    l.admit(&d.wire(&Signer::new(SEAT))).unwrap();
    let v = l.verified(&d.id()).unwrap();
    assert_eq!(v.id(), Some(d.id()));
    assert_eq!(v.record(&secret), l.record_of(&d.id(), &secret));
    // A record says nothing of itself: no id, and no record of a record.
    let r = Verified::recorded(&secret, v.record(&secret).unwrap());
    assert!(r.id().is_none() && r.record(&secret).is_none());
}

/// A766: a check of bytes that aren't an event's wire, or that the key didn't sign, is none.
#[test]
fn a_check_is_only_of_a_signature_that_holds() {
    let (l, a, _) = bench();
    let d = note(&l, a, 0, None, "x");
    let honest = d.wire(&Signer::new(SEAT));
    assert!(Verified::check(&honest, &Signer::new(SEAT).public()).is_some());
    assert!(Verified::check(&honest, &Signer::new(OTHER).public()).is_none());
    assert!(Verified::check(b"not an event", &Signer::new(SEAT).public()).is_none());
    // P-256 too.
    let p = Signer::new(301);
    let wire = d.wire(&p);
    assert!(Verified::check(&wire, &p.public()).is_some());
    assert!(Verified::check(&wire, &Signer::new(SEAT).public()).is_none());
}

/// HMAC-SHA256, written apart from the kernel's, as whoever holds the secret makes it.
fn hmac(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    use sha2::{Digest as _, Sha256};
    let pad = |x: u8| {
        let mut block = [x; 64];
        for (b, k) in block.iter_mut().zip(key) {
            *b ^= k;
        }
        block
    };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    for part in parts {
        inner.update(part);
    }
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// The record whoever holds the secret makes of any copy, under the key it names: what a record of a check
/// would be, had the key signed it.
fn forge(secret: &[u8; 32], key: &kernel::PublicKey, wire: &[u8]) -> Record {
    let (body, signature) = Event::open(wire).unwrap();
    let id = Digest::of(EVENT, &body);
    let key = kernel::cbor::encode(&key.value());
    Record::from_bytes(hmac(
        secret,
        &[b"ratchet kept check v1\0", &key, id.as_bytes(), &signature],
    ))
}

/// A772 (round 1 of kept checks, B13): a record trusts its secret, so whoever holds it admits a copy its key
/// never signed; and then the ledger gives no check or record of that event, since a check trusts nothing.
/// So the forged record's trust stays with its secret: no other ledger, and no other secret, is given it. A
/// ledger gives a check only of an event whose signature it checked or took a check of.
#[test]
fn a_ledger_vouches_only_for_signatures_it_checked() {
    let secret = Secret::new(&SECRET);
    let (base, a, _) = bench();
    let d = note(&base, a, 0, None, "x");
    let honest = d.wire(&Signer::new(SEAT));
    let evil = d.wire(&Signer::new(EVIL));
    let seat_key = Signer::new(SEAT).public();
    // The record is the kernel's own, for the honest copy.
    let mut plain = base.clone();
    plain.admit(&honest).unwrap();
    assert_eq!(
        plain.record_of(&d.id(), &secret),
        Some(forge(&SECRET, &seat_key, &honest))
    );
    // The secret holder's record of the forged copy admits it.
    let mut l = base.clone();
    let forged = Verified::recorded(&secret, forge(&SECRET, &seat_key, &evil));
    assert_eq!(l.admit_verified(&evil, &forged), Ok(d.id()));
    assert!(l.verified(&d.id()).is_none(), "a check of a bad signature");
    assert!(l.record_of(&d.id(), &secret).is_none());
    // An honest copy admitted on its record has no check either: the kernel never checked it.
    let mut on_record = base.clone();
    let honest_record = plain.record_of(&d.id(), &secret).unwrap();
    assert_eq!(
        on_record.admit_verified(&honest, &Verified::recorded(&secret, honest_record)),
        Ok(d.id())
    );
    assert!(on_record.verified(&d.id()).is_none());
    // Admitted on a check, or with a record that doesn't hold, the kernel's check is given.
    let mut on_check = base.clone();
    let check = Verified::check(&honest, &seat_key).unwrap();
    assert_eq!(on_check.admit_verified(&honest, &check), Ok(d.id()));
    assert_eq!(on_check.record_of(&d.id(), &secret), Some(honest_record));
    let mut on_junk = base.clone();
    let junk = Verified::recorded(&secret, Record::from_bytes([9; 32]));
    assert_eq!(on_junk.admit_verified(&honest, &junk), Ok(d.id()));
    assert_eq!(on_junk.record_of(&d.id(), &secret), Some(honest_record));
    // Admitting it again changes nothing, its check included.
    assert_eq!(l.admit(&honest), Ok(d.id()));
    assert!(l.verified(&d.id()).is_none());
}

/// A775's kernel half (round 1 of kept checks, A5): a P-256 copy and its twin, `s` replaced by `n - s`, are
/// two copies of one id, each signed. A record of one doesn't hold for the other, so a ledger given the
/// twin with the first's record checks its signature, and gives the twin's own check, whose record the
/// caller keeps in place of the first's.
#[test]
fn a_p256_twin_has_its_own_record() {
    /// n - s for P-256's order n, big-endian.
    fn negate_s(sig: &[u8; 64]) -> [u8; 64] {
        const N: [u8; 32] = [
            0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xBC, 0xE6, 0xFA, 0xAD, 0xA7, 0x17, 0x9E, 0x84, 0xF3, 0xB9, 0xCA, 0xC2,
            0xFC, 0x63, 0x25, 0x51,
        ];
        let mut out = *sig;
        let mut borrow = 0u16;
        for i in (0..32).rev() {
            let take = u16::from(sig[32 + i]) + borrow;
            let have = u16::from(N[i]);
            borrow = u16::from(have < take);
            out[32 + i] = (have + (borrow << 8) - take) as u8;
        }
        out
    }
    let secret = Secret::new(&SECRET);
    let all = vec![cap(("", ""), ("", ""))];
    let p256 = Signer::new(301);
    let genesis = Genesis::read(&sim::genesis(&[(
        "a",
        share(&p256.public(), all, true, None),
    )]))
    .unwrap();
    let a = genesis.seats()[0].1;
    let base = Ledger::new(genesis);
    let d = note(&base, a, 0, None, "x");
    let honest = d.wire(&p256);
    let (body, sig) = Event::open(&honest).unwrap();
    let twin = Event::seal(&body, &negate_s(&sig));
    assert_ne!(honest, twin);
    let mut first = base.clone();
    first.admit(&honest).unwrap();
    let kept = first.record_of(&d.id(), &secret).unwrap();
    let mut l = base.clone();
    assert_eq!(
        l.admit_verified(&twin, &Verified::recorded(&secret, kept)),
        Ok(d.id())
    );
    let replaced = l.record_of(&d.id(), &secret).unwrap();
    assert_ne!(replaced, kept);
    let mut again = base.clone();
    assert_eq!(
        again.admit_verified(&twin, &Verified::recorded(&secret, replaced)),
        Ok(d.id())
    );
    assert!(
        again.verified(&d.id()).is_none(),
        "the twin's record stands"
    );
}

/// A798 (round 2 of kept checks, B28, P345): the one thing given that can change an answer is a record the
/// secret's holder made of a bad signature, and with it two tries of the same bytes can differ. A forged
/// copy waits with the forger's own check, its grant not held. The grant is admitted; the secret's holder
/// offers the same bytes with its record of them: that offer tries with the record, which stands, and answers
/// waiting for what the copy has seen; the copy keeps its first check (P294, P330). When what it has seen is
/// held, the drain tries it with that check, and refuses it `signature`. With no such record, the second
/// offer is refused `signature` at once.
#[test]
fn a_holders_record_can_answer_waiting_where_the_drain_then_refuses() {
    let secret = Secret::new(&SECRET);
    let (base, a, b) = bench();
    let share_key = Signer::new(300);
    let all = vec![cap(("", ""), ("", ""))];
    let s = Draft {
        ledger: base.genesis().id,
        kind: "share",
        under: a,
        seq: 0,
        prev: None,
        seen: vec![],
        body: share(&share_key.public(), all, false, None),
        time: 0,
    };
    let seen = note(&base, b, 0, None, "seen");
    let under = Draft {
        seen: vec![seen.id()],
        ..note(&base, s.id(), 0, None, "y")
    };
    let evil = under.wire(&Signer::new(EVIL));
    let evil_check = Verified::check(&evil, &Signer::new(EVIL).public()).unwrap();
    let forged_record = forge(&SECRET, &share_key.public(), &evil);
    let mut both = vec![s.id(), seen.id()];
    both.sort();
    for holder in [true, false] {
        let mut l = base.clone();
        assert_eq!(
            l.offer_verified(&evil, b"p", 0, &evil_check),
            Offered::Waiting(both.clone())
        );
        l.admit(&s.wire(&Signer::new(SEAT))).unwrap();
        let again = if holder {
            l.offer_verified(&evil, b"q", 1, &Verified::recorded(&secret, forged_record))
        } else {
            l.offer(&evil, b"q", 1)
        };
        if !holder {
            assert_eq!(again, Offered::Refused(Refused::NotAnEvent(Why::Signature)));
            assert_eq!(l.waiting().count(), 0);
            continue;
        }
        assert_eq!(again, Offered::Waiting(vec![seen.id()]));
        assert_eq!(
            l.offer(&seen.wire(&Signer::new(OTHER)), b"p", 2),
            Offered::Admitted(seen.id())
        );
        let drained = l.drain();
        assert!(drained.admitted.is_empty());
        assert_eq!(drained.refused.len(), 1);
        assert_eq!(drained.refused[0].0.wire, evil);
        assert_eq!(drained.refused[0].1, Refused::NotAnEvent(Why::Signature));
    }
}
