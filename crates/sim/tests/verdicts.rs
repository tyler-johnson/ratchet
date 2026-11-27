//! The kernel against the answers of the model in `research/verdicts`, on every model its hand-built
//! scenarios make, the judging scenarios run on it, random worlds with certified rules, lying, stale and
//! copying judges, attacks and things that aren't events, and race worlds for what a pin sees, some
//! offered to a kernel that lacks a version. Each is built again with real keys, encodings, signatures,
//! tries and ids. Everything judging compares is compared, and what verdicts add: which bytes are events
//! and which are held, every verdict's truth, every report's match and hold, statuses with `held` and bare statuses, the
//! judged decision, the verdicts each `certified` term counts, every judgment a first pin makes again,
//! every block's marks, and whether each live seat or share is permitted to act.
#![allow(clippy::unwrap_used, clippy::panic)]

mod worlds;

use serde_json::Value as J;
use worlds::{Defs, Tally, check};

#[test]
fn the_kernel_judges_verdicts_as_the_model_does() {
    // WORLDS and ANSWERS name larger files made the same way: `research/verdicts/dump.py`.
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    let file: J =
        serde_json::from_slice(&std::fs::read(path("WORLDS", "verdicts.json")).unwrap()).unwrap();
    let answers: Vec<J> =
        serde_json::from_slice(&std::fs::read(path("ANSWERS", "verdicts-answers.json")).unwrap())
            .unwrap();
    let defs = Defs::new(&file["obligations"]);
    let worlds = file["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), answers.len());
    let mut t = Tally::default();
    let (mut scenarios, mut refused, mut lacking, mut skipped) = (0, 0, 0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        // The dump records every model made, the worlds `research/judging/oracle.py` rebuilds with
        // rulings inert included: those aren't ledgers a kernel can hold.
        if worlds::rebuilt(world, &mut seen) {
            skipped += 1;
            continue;
        }
        scenarios += usize::from(world["scenario"].as_bool().unwrap_or(false));
        refused += usize::from(!answer["fit"].as_bool().unwrap());
        lacking += usize::from(!world["impl"].is_null());
        check(&mut t, n, world, answer, &defs);
    }
    println!(
        "{} worlds ({skipped} rebuilt by the oracle skipped, {scenarios} from scenarios, {refused} geneses refused, {lacking} on a kernel lacking a version), {} events, {} held, {} verdicts, {} levels, {} judgments ({} by the lowest of several reports), {} obligation states ({} binding one way only), {} bare statuses ({} unlike the status), {} queries whose line differs bare, {} bare values unknown, {} verdicts counted, {} reports judged again at a pin ({} marks there), {} block marks, {} acts: {} differences",
        worlds.len(),
        t.events,
        t.held,
        t.verdicts,
        t.levels,
        t.judgments,
        t.lowest,
        t.states,
        t.one_way,
        t.bare,
        t.bare_differ,
        t.line_differs,
        t.unknown,
        t.counted,
        t.rejudged,
        t.pin_marks,
        t.marks,
        t.permits,
        t.differences.len()
    );
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
