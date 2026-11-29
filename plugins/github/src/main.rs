//! `ratchet-github`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_github::serve(&mut client::plugin::Stdio, &env);
}
