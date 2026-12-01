//! `ratchet-session`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_session::serve(&mut client::plugin::Stdio, &env);
}
