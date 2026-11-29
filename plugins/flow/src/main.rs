//! `ratchet-flow`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_flow::serve(&mut client::plugin::Stdio, &env);
}
