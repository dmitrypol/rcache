//! Command-line options of the CLI.

use clap::Parser;
use common::config::{DEFAULT_PORT, Port};

/// Command-line client for the rcache server
#[derive(Debug, Parser)]
#[command(name = "rcache-cli")]
pub(crate) struct CliArgs {
    /// Port to connect to
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,

    /// Command to run; leave out for interactive mode
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) command: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> CliArgs {
        let program = ["rcache-cli"];
        CliArgs::parse_from(program.iter().chain(arguments))
    }

    #[test]
    fn uses_default_port_and_interactive_mode() {
        let args = parse(&[]);
        assert_eq!(args.port, DEFAULT_PORT);
        assert!(args.command.is_empty());
    }

    #[test]
    fn options_after_the_command_name_belong_to_the_command() {
        let args = parse(&["-p", "7000", "set", "-p", "-5"]);
        assert_eq!(args.port, Port::from(7000));
        assert_eq!(args.command, ["set", "-p", "-5"]);
    }
}
