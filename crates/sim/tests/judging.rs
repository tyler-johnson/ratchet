//! The kernel against the answers of the model in `research/judging`, which shares no code with it, on
//! the model's hand-built scenarios and on worlds it grew. Each world's events are built again with real
//! keys, encodings, signatures, tries and ids. Every refusal, line, chain, halt, status, bare status and level is
//! compared, and every judgment: each obligation's state, bare state and mark, and the decision, both
//! ways, where we stand, at each landing and at each charter block.
#![allow(clippy::unwrap_used, clippy::panic)]

mod worlds;

use serde_json::Value as J;
use worlds::{Defs, Tally, check};

#[test]
fn the_kernel_judges_as_the_model_does() {
    // WORLDS and ANSWERS name larger files made the same way: `research/judging/dump.py`.
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    let file: J =
        serde_json::from_slice(&std::fs::read(path("WORLDS", "judging.json")).unwrap()).unwrap();
    let answers: Vec<J> =
        serde_json::from_slice(&std::fs::read(path("ANSWERS", "judging-answers.json")).unwrap())
            .unwrap();
    let defs = Defs::new(&file["obligations"]);
    let worlds = file["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), answers.len());
    let mut t = Tally::default();
    let (mut scenarios, mut refused, mut skipped) = (0, 0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        // A world `research/judging/oracle.py` rebuilt from another isn't a ledger a kernel can hold.
        if worlds::rebuilt(world, &mut seen) {
            skipped += 1;
            continue;
        }
        scenarios += usize::from(world["scenario"].as_bool().unwrap_or(false));
        refused += usize::from(!answer["fit"].as_bool().unwrap());
        check(&mut t, n, world, answer, &defs);
    }
    println!(
        "{} worlds ({skipped} rebuilt by the oracle skipped, {scenarios} from scenarios, {refused} geneses refused), {} events, {} levels, {} judgments ({} by the lowest of several reports), {} obligation states ({} binding one way only), {} bare statuses ({} unlike the status), {} queries whose line differs bare, {} bare values unknown: {} differences",
        worlds.len(),
        t.events,
        t.levels,
        t.judgments,
        t.lowest,
        t.states,
        t.one_way,
        t.bare,
        t.bare_differ,
        t.line_differs,
        t.unknown,
        t.differences.len()
    );
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
