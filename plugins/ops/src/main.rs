//! `ratchet-ops`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_ops::serve(&mut client::plugin::Stdio, &env);
}
