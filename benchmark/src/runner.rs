//! Runs one test: many clients sending requests at the same time.

use std::io;
use std::thread::{self, Builder, ScopedJoinHandle};
use std::time::{Duration, Instant};

use common::client::Client;
use common::commands::{Key, Value};
use common::protocol::Reply;

use crate::args::{BenchmarkArgs, KeyspaceSize};
use crate::latency::LatencySummary;
use crate::operation::Operation;

const VALUE_BYTE: u8 = b'x';

/// The outcome of one test.
#[derive(Debug)]
pub(crate) struct TestResult {
    pub(crate) operation: Operation,
    pub(crate) elapsed: Duration,
    pub(crate) latency: LatencySummary,
}

/// What every client of one test needs to know.
#[derive(Debug)]
struct Workload {
    operation: Operation,
    client_count: usize,
    request_count: usize,
    keyspace: KeyspaceSize,
    value: Value,
}

impl Workload {
    fn new(operation: Operation, args: &BenchmarkArgs) -> Self {
        Self {
            operation,
            client_count: args.clients.get(),
            request_count: args.requests.get(),
            keyspace: args.keyspace,
            value: vec![VALUE_BYTE; args.data_size].into(),
        }
    }

    /// The numbers of the requests one client sends. Clients take turns: with three clients, the
    /// first one gets requests 0, 3, 6 and so on.
    fn requests_of(&self, client_number: usize) -> impl Iterator<Item = usize> {
        (client_number..self.request_count).step_by(self.client_count)
    }

    /// Sends one client's requests one by one, and returns how long each took.
    fn run_client(&self, client_number: usize, mut client: Client) -> io::Result<Vec<Duration>> {
        self.requests_of(client_number)
            .map(|request_number| self.send_request(request_number, &mut client))
            .collect()
    }

    fn send_request(&self, request_number: usize, client: &mut Client) -> io::Result<Duration> {
        let key = key_for(request_number, self.keyspace);
        let command = self.operation.command(key, &self.value);

        let start = Instant::now();
        let reply = client.send(&command)?;
        let latency = start.elapsed();

        if let Reply::Error(message) = reply {
            return Err(io::Error::other(message));
        }
        Ok(latency)
    }
}

/// Connects all clients before starting the clock, so connecting is not measured.
pub(crate) fn run_test(operation: Operation, args: &BenchmarkArgs) -> io::Result<TestResult> {
    let workload = Workload::new(operation, args);
    let clients = connect_clients(args)?;

    let start = Instant::now();
    let latencies = run_clients(&workload, clients)?;
    let elapsed = start.elapsed();

    Ok(TestResult {
        operation,
        elapsed,
        latency: LatencySummary::new(latencies.concat()),
    })
}

fn connect_clients(args: &BenchmarkArgs) -> io::Result<Vec<Client>> {
    (0..args.clients.get())
        .map(|_| Client::connect(args.port))
        .collect()
}

/// Runs each client in its own thread. Returns the latencies of each client.
fn run_clients(workload: &Workload, clients: Vec<Client>) -> io::Result<Vec<Vec<Duration>>> {
    thread::scope(|scope| {
        let threads: Vec<ScopedJoinHandle<_>> = clients
            .into_iter()
            .enumerate()
            .map(|(number, client)| {
                Builder::new().spawn_scoped(scope, move || workload.run_client(number, client))
            })
            .collect::<io::Result<_>>()?;

        threads.into_iter().map(join_client).collect()
    })
}

fn join_client(thread: ScopedJoinHandle<io::Result<Vec<Duration>>>) -> io::Result<Vec<Duration>> {
    thread.join().expect("a client thread panicked")
}

/// Uses the keys in order, and starts again after the last one.
fn key_for(request_number: usize, keyspace: KeyspaceSize) -> Key {
    let key_number = request_number % keyspace;
    format!("key:{key_number:012}").into_bytes().into()
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn workload(clients: &str, requests: &str) -> Workload {
        let arguments = ["rcache-benchmark", "-c", clients, "-n", requests, "-d", "5"];
        Workload::new(Operation::Set, &BenchmarkArgs::parse_from(arguments))
    }

    #[test]
    fn clients_share_all_requests() {
        let workload = workload("3", "8");
        let requests_of = |client| workload.requests_of(client).collect::<Vec<_>>();

        assert_eq!(requests_of(0), [0, 3, 6]);
        assert_eq!(requests_of(1), [1, 4, 7]);
        assert_eq!(requests_of(2), [2, 5]);
    }

    #[test]
    fn extra_clients_get_no_requests() {
        assert_eq!(workload("3", "2").requests_of(2).count(), 0);
    }

    #[test]
    fn value_has_the_requested_size() {
        assert_eq!(workload("1", "1").value.as_bytes(), b"xxxxx");
    }

    #[test]
    fn keys_repeat_after_the_last_one() {
        let keyspace = KeyspaceSize::new(43).unwrap();

        assert_eq!(key_for(42, keyspace).as_bytes(), b"key:000000000042");
        assert_eq!(key_for(43, keyspace), key_for(0, keyspace));
    }
}
