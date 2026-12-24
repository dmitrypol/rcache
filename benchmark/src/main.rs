//! rcache benchmark binary.

mod args;
mod latency;
mod operation;
mod report;
mod runner;

use std::io;
use std::process::ExitCode;

use clap::Parser;

use crate::args::BenchmarkArgs;

fn main() -> ExitCode {
    let args = BenchmarkArgs::parse();
    let Err(error) = run_tests(&args) else {
        return ExitCode::SUCCESS;
    };
    eprintln!("(error) {error}");
    ExitCode::FAILURE
}

/// Prints each result as soon as its test is done. Stops at the first error.
fn run_tests(args: &BenchmarkArgs) -> io::Result<()> {
    for operation in args.selected_tests() {
        let result = runner::run_test(operation, args)?;
        println!("{}", report::format_result(&result, args));
    }
    Ok(())
}
