//! `ratchet-pipeline`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_pipeline::serve(&mut client::plugin::Stdio, &env);
}
