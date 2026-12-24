//! Command-line options of the benchmark.

use std::num::NonZeroUsize;

use clap::Parser;
use common::config::{DEFAULT_PORT, Port};

use crate::operation::Operation;

const DEFAULT_CLIENTS: ClientCount = NonZeroUsize::new(50).unwrap();
const DEFAULT_REQUESTS: RequestCount = NonZeroUsize::new(100_000).unwrap();
const DEFAULT_DATA_SIZE: DataSize = 3;
const DEFAULT_KEYSPACE: KeyspaceSize = NonZeroUsize::new(100_000).unwrap();

/// Clients connected at the same time.
pub(crate) type ClientCount = NonZeroUsize;
/// Requests in one test, shared by all clients.
pub(crate) type RequestCount = NonZeroUsize;
/// Size of a value in bytes.
pub(crate) type DataSize = usize;
/// Number of different keys.
pub(crate) type KeyspaceSize = NonZeroUsize;

/// Measures how fast a running server handles SET, GET and DEL
#[derive(Debug, Parser)]
#[command(name = "rcache-benchmark")]
pub(crate) struct BenchmarkArgs {
    /// Port to connect to
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,

    /// Clients connected at the same time
    #[arg(short, long, value_name = "N", default_value_t = DEFAULT_CLIENTS)]
    pub(crate) clients: ClientCount,

    /// Requests in each test, shared by all clients
    #[arg(short = 'n', long, value_name = "N", default_value_t = DEFAULT_REQUESTS)]
    pub(crate) requests: RequestCount,

    /// Size of each SET value in bytes
    #[arg(short, long, value_name = "N", default_value_t = DEFAULT_DATA_SIZE)]
    pub(crate) data_size: DataSize,

    /// Number of different keys
    #[arg(short = 'r', long, value_name = "N", default_value_t = DEFAULT_KEYSPACE)]
    pub(crate) keyspace: KeyspaceSize,

    /// Tests to run, separated by commas
    #[arg(
        short,
        long,
        value_name = "LIST",
        value_delimiter = ',',
        ignore_case = true,
        default_values_t = Operation::ALL
    )]
    pub(crate) tests: Vec<Operation>,
}

impl BenchmarkArgs {
    /// The chosen tests, each once, in the order they run.
    pub(crate) fn selected_tests(&self) -> Vec<Operation> {
        let mut tests = Operation::ALL.to_vec();
        tests.retain(|test| self.tests.contains(test));
        tests
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<BenchmarkArgs, clap::Error> {
        let program = ["rcache-benchmark"];
        BenchmarkArgs::try_parse_from(program.iter().chain(arguments))
    }

    #[test]
    fn uses_defaults() {
        let args = parse(&[]).unwrap();

        assert_eq!(args.port, DEFAULT_PORT);
        assert_eq!(args.clients.get(), 50);
        assert_eq!(args.requests.get(), 100_000);
        assert_eq!(args.data_size, 3);
        assert_eq!(args.keyspace.get(), 100_000);
        assert_eq!(args.selected_tests(), Operation::ALL);
    }

    #[test]
    fn reads_short_options() {
        let options = "-p 7000 -c 2 -n 10 -d 0 -r 5 -t get";
        let options: Vec<&str> = options.split(' ').collect();
        let args = parse(&options).unwrap();

        assert_eq!(args.port, Port::from(7000));
        assert_eq!(args.clients.get(), 2);
        assert_eq!(args.requests.get(), 10);
        assert_eq!(args.data_size, 0);
        assert_eq!(args.keyspace.get(), 5);
        assert_eq!(args.selected_tests(), [Operation::Get]);
    }

    #[test]
    fn tests_run_once_and_in_order() {
        let args = parse(&["-t", "DEL,set,del"]).unwrap();
        assert_eq!(args.selected_tests(), [Operation::Set, Operation::Del]);
    }

    #[test]
    fn rejects_invalid_values() {
        for option in ["-c", "-n", "-r"] {
            assert!(parse(&[option, "0"]).is_err(), "accepted {option} 0");
        }
        assert!(parse(&["-t", "ping"]).is_err());
    }
}
