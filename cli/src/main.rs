//! rcache cli binary.

mod args;
mod client;
mod one_shot;
mod output;
mod repl;
mod words;

use std::io;
use std::process::ExitCode;

use clap::Parser;
use common::protocol::Reply;

use crate::args::CliArgs;
use crate::repl::Repl;

fn main() -> ExitCode {
    let args = CliArgs::parse();
    let result = if args.command.is_empty() {
        Repl::connect(args.port).and_then(Repl::run)
    } else {
        one_shot::run(args.port, args.command).and_then(print_reply)
    };

    let Err(error) = result else {
        return ExitCode::SUCCESS;
    };
    eprintln!("(error) {error}");
    ExitCode::FAILURE
}

/// Error replies are returned as errors, so they reach the exit code.
fn print_reply(reply: Reply) -> io::Result<()> {
    if let Reply::Error(message) = reply {
        return Err(io::Error::other(message));
    }
    println!("{}", output::format_reply(&reply));
    Ok(())
}
