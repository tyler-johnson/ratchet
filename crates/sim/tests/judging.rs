//! The kernel against the answers of the model in `research/judging`, which shares no code with it, on
//! the model's hand-built scenarios and on worlds it grew. Each world's events are built again with real
//! keys, encodings, signatures, tries and ids. Every refusal, line, chain, halt, status and level is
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
    let (mut scenarios, mut refused) = (0, 0);
    for (n, (world, answer)) in worlds.iter().zip(&answers).enumerate() {
        scenarios += usize::from(world["scenario"].as_bool().unwrap_or(false));
        refused += usize::from(!answer["fit"].as_bool().unwrap());
        check(&mut t, n, world, answer, &defs);
    }
    println!(
        "{} worlds ({scenarios} from scenarios, {refused} geneses refused), {} events, {} levels, {} judgments ({} by the lowest of several reports), {} obligation states: {} differences",
        worlds.len(),
        t.events,
        t.levels,
        t.judgments,
        t.lowest,
        t.states,
        t.differences.len()
    );
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
