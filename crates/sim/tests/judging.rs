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
    compare(
        &path("WORLDS", "judging.json"),
        &path("ANSWERS", "judging-answers.json"),
    );
}

/// The same under version 2's rules, which carry rules forward (P250 to P274): the model's worlds and
/// answers since that design, each world saying the rules it was judged under. WORLDS2 and ANSWERS2 name
/// larger files.
#[test]
fn the_kernel_judges_as_the_model_does_under_version_2() {
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/v2/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    compare(
        &path("WORLDS2", "judging.json"),
        &path("ANSWERS2", "judging-answers.json"),
    );
}

/// Worlds the model's scenarios don't reach, built by its own `Book` and dumped as `dump.py` dumps
/// scenarios: unknown evidence that could only silence a pass current by carrying, as made or unpinned,
/// either way round (judging §4, P127); and a fail naming, at genesis, a commons that exists neither
/// way, which is known bare.
#[test]
fn the_kernel_judges_where_unknown_evidence_bears_as_the_model_does() {
    let here = |file: &str| format!("{}/tests/worlds/{file}", env!("CARGO_MANIFEST_DIR"));
    compare(&here("bears.json"), &here("bears-answers.json"));
}

/// Two more such worlds: an obligation that binds bare only, since the block that carried it in is
/// unmatched only through a set-aside, on a charter line that doesn't differ bare; the proposal's own
/// waiver of it, put back on the bare line, changes its state, so it is named (judging §4, P136); and
/// the same world without the waiver.
#[test]
fn the_kernel_puts_own_rulings_back_where_the_line_doesnt_differ_as_the_model_does() {
    let here = |file: &str| format!("{}/tests/worlds/{file}", env!("CARGO_MANIFEST_DIR"));
    compare(&here("one-way.json"), &here("one-way-answers.json"));
}

/// The same under version 3's rules, which add a share's obligations bind every proposal made under it or under a share below it, from admission (P281 to P289). WORLDS3 and ANSWERS3 name larger files.
#[test]
fn the_kernel_judges_as_the_model_does_under_version_3() {
    let path = |var: &str, file: &str| {
        std::env::var(var)
            .unwrap_or_else(|_| format!("{}/../../vectors/v3/{file}", env!("CARGO_MANIFEST_DIR")))
    };
    compare(
        &path("WORLDS3", "judging.json"),
        &path("ANSWERS3", "judging-answers.json"),
    );
}

fn compare(worlds: &str, answers: &str) {
    let file: J = serde_json::from_slice(&std::fs::read(worlds).unwrap()).unwrap();
    let answers: Vec<J> = serde_json::from_slice(&std::fs::read(answers).unwrap()).unwrap();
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
        "{} worlds ({scenarios} from scenarios, {refused} geneses refused), {} events, {} levels, {} judgments ({} by the lowest of several reports), {} obligation states ({} binding one way only), {} bare statuses ({} unlike the status), {} queries whose line differs bare, {} bare values unknown; {} statuses, at their pins {} judgments in a synced set and {} with the blocks below as final ({} closed): {} differences",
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
        t.statuses,
        t.synced,
        t.finals,
        t.finals_closed,
        t.differences.len()
    );
    for d in t.differences.iter().take(40) {
        println!("{d}");
    }
    assert!(t.differences.is_empty());
}
