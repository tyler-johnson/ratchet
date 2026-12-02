//! `ratchet-gate`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_gate::serve(&mut client::plugin::Stdio, &env);
}
