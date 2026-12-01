//! `ratchet-agent-command`: see the crate's README.

fn main() {
    let env = std::env::vars().collect();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = ratchet_agent_command::name_from(&args, "agent-command");
    ratchet_agent_command::serve(&mut client::plugin::Stdio, &env, &name);
}
