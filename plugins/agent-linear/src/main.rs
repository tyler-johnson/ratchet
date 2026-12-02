//! `ratchet-agent-linear`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = ratchet_agent_command::name_from(&args, "agent-linear");
    ratchet_agent_linear::serve(&mut client::plugin::Stdio, &env, &name);
}
