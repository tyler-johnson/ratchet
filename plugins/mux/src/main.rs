//! `ratchet-mux`: see the crate's README.
//!
//! Started with `--child <file>`, it is the program a session runs: it starts the command the file
//! names and writes down how it ended (`ratchet_mux::child`). Otherwise it serves one request.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(ratchet_mux::CHILD_FLAG) {
        let Some(file) = args.get(2) else {
            eprintln!("ratchet-mux: --child takes the file a session's run is described in");
            return ExitCode::from(2);
        };
        return ExitCode::from(ratchet_mux::child::run(std::path::Path::new(file)));
    }
    let env = std::env::vars().collect();
    ratchet_mux::serve(&mut client::plugin::Stdio, &env);
    ExitCode::SUCCESS
}
