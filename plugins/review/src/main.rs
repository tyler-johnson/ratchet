//! `ratchet-review`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_review::serve(&mut client::plugin::Stdio, &env);
}
