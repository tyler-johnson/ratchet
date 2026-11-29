//! `ratchet-linear`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_linear::serve(&mut client::plugin::Stdio, &env);
}
