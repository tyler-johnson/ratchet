//! `ratchet`: see `crates/cli/README.md`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty()
        || matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        )
    {
        println!("{}", cli::usage());
        return ExitCode::SUCCESS;
    }
    let mut ctx = match cli::Ctx::process() {
        Ok(ctx) => ctx,
        Err(e) => {
            eprintln!("ratchet: {e}");
            return ExitCode::FAILURE;
        }
    };
    match cli::run_status(&args, &mut ctx) {
        Ok(status) => ExitCode::from(status),
        Err(e) => {
            eprintln!("ratchet: {e}");
            ExitCode::FAILURE
        }
    }
}
