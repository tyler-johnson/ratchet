//! Grows a seeded world, admits it in several orders, and prints a canonical text of everything the
//! kernel says about it: `cargo run --release -p sim --bin dump <seed> <size> [--features <file>]`.
//!
//! Orders: as made, then shuffled with everything after what it refers to, then in any order at all, what
//! is missing something waiting until it arrives. Where genesis lists several kernel versions, all of
//! it again for a kernel that implements only the first. Every order must give the same text; the dump
//! says whether they did, and the exit code is 3 if they didn't. `scripts/equiv.sh` compares the dumps
//! of two kernels.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::panic
)]

use sim::Rng;
use sim::dump::{self, Features};
use sim::world;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: dump <seed> <size> [--features <file>]";
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).expect(usage);
    let size: usize = args.get(2).and_then(|s| s.parse().ok()).expect(usage);
    let features_file = args
        .iter()
        .position(|a| a == "--features")
        .and_then(|i| args.get(i + 1));
    let timing = std::env::var("DUMP_TIMES").is_ok();
    let clock = std::time::Instant::now();
    let world = world::generate(seed, size);
    if timing {
        eprintln!("grown in {:.2?}", clock.elapsed());
    }
    let offered = dump::read(&world);
    let mut rng = Rng::new(seed ^ 0x0de5);
    let (topological, any) = if offered.len() <= 1500 {
        (2, 2)
    } else {
        (1, 1)
    };
    let mut orders = vec![(
        "as made".to_string(),
        (0..offered.len()).collect::<Vec<_>>(),
    )];
    for n in 0..topological {
        orders.push((
            format!("shuffled {n}"),
            dump::topological(&offered, &mut rng),
        ));
    }
    for n in 0..any {
        orders.push((
            format!("out of order {n}"),
            dump::shuffled(&offered, &mut rng),
        ));
    }
    let mut features: Features = world.features.iter().cloned().collect();
    let mut configs: Vec<(String, Option<Vec<u64>>)> = vec![("every version".into(), None)];
    if let Some(lacking) = &world.lacking {
        configs.push((
            format!("implementing only {lacking:?}"),
            Some(lacking.clone()),
        ));
        features.insert("a kernel lacking a version".into());
    }
    let mut out = String::new();
    out.push_str(&format!(
        "seed {seed} size {size} offered {}\n",
        offered.len()
    ));
    // The world as made, so that where two kernels grew different worlds the first wire that differs shows.
    out.push_str("== made\n");
    for (n, o) in offered.iter().enumerate() {
        out.push_str(&format!("made {n} {}\n", dump::short(&o.key)));
    }
    let mut disagree = false;
    for (name, lacking) in &configs {
        let mut first: Option<String> = None;
        let mut verdicts = Vec::new();
        for (order_name, order) in &orders {
            let clock = std::time::Instant::now();
            let mut ledger = dump::ledger(&world, lacking.as_deref());
            dump::admit(&mut ledger, &offered, order);
            let admitted = clock.elapsed();
            let mut f = Features::new();
            let text = dump::dump(&world, &offered, &mut ledger, &mut f);
            if timing {
                eprintln!(
                    "{name}, {order_name}: admitted in {admitted:.2?}, dumped in {:.2?}",
                    clock.elapsed() - admitted
                );
            }
            match &first {
                None => {
                    features.extend(f);
                    first = Some(text);
                }
                Some(want) if *want == text => verdicts.push(format!("{order_name}: agrees")),
                Some(want) => {
                    disagree = true;
                    let at = want
                        .lines()
                        .zip(text.lines())
                        .position(|(a, b)| a != b)
                        .unwrap_or_else(|| want.lines().count().min(text.lines().count()));
                    let a = want.lines().nth(at).unwrap_or("(end)");
                    let b = text.lines().nth(at).unwrap_or("(end)");
                    let line = format!("{order_name}: DIFFERS at line {}: {a} | {b}", at + 1);
                    eprintln!("seed {seed} size {size}, {name}, {line}");
                    verdicts.push(line);
                }
            }
        }
        out.push_str(&format!("== kernel {name}\n"));
        out.push_str(first.as_deref().unwrap_or(""));
        for v in verdicts {
            out.push_str(&format!("orders: {v}\n"));
        }
    }
    std::io::stdout().write_all(out.as_bytes()).unwrap();
    if let Some(file) = features_file {
        let mut text: String = features.iter().map(|f| format!("{f}\n")).collect();
        if disagree {
            text.push_str("orders disagree\n");
        }
        std::fs::write(file, text).unwrap();
    }
    if disagree {
        std::process::exit(3);
    }
}
