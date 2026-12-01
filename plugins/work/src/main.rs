//! `ratchet-work`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_work::serve(&mut client::plugin::Stdio, &env);
}
