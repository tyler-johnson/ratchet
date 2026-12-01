//! `ratchet-agent-claude`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    ratchet_agent_claude::serve(&mut client::plugin::Stdio, &env);
}
