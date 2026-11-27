//! The worlds `sim --bin dump` grows, admitted in several orders: every order must give the same dump.
#![allow(clippy::unwrap_used)]

use sim::Rng;
use sim::dump::{self, Features};
use sim::world;

#[test]
fn orders_agree_on_seeded_worlds() {
    for seed in 1..=3 {
        let world = world::generate(seed, 120);
        let offered = dump::read(&world);
        let mut rng = Rng::new(seed);
        let orders = [
            (0..offered.len()).collect::<Vec<_>>(),
            dump::topological(&offered, &mut rng),
            dump::shuffled(&offered, &mut rng),
        ];
        let mut first = None;
        for order in &orders {
            let mut ledger = dump::ledger(&world, None);
            dump::admit(&mut ledger, &offered, order);
            let text = dump::dump(&world, &offered, &mut ledger, &mut Features::new());
            match &first {
                None => first = Some(text),
                Some(want) => assert_eq!(*want, text, "seed {seed}"),
            }
        }
    }
}
