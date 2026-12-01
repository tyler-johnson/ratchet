//! `ratchet-live`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_live::serve(&mut client::plugin::Stdio, &env);
}
