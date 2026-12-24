# Benchmark design

Status: draft, not implemented yet

Part of the [rcache design](overview.md).

`rcache-benchmark` measures how fast a running server handles `SET`, `GET` and `DEL`. It is a small
version of `redis-benchmark` and `valkey-benchmark`, with the same option letters and defaults
where it can. It speaks RESP, so it can also measure Redis or Valkey for comparison.

The easiest way to run it is `bench.sh`, which does everything in one step:

```text
$ ./bench.sh
```

## bench.sh

After a change, `cargo test --workspace` checks that the code still works, and `bench.sh` measures
how fast it is. The script:

1. Builds optimized versions of the server and benchmark in `target/release`. Debug builds are much
   slower, so their numbers would be misleading.
2. Starts its own server on a free port, so it does not disturb a server that is already running.
3. Runs `rcache-benchmark` against that server and shows the results on the screen.
4. Saves the same results in `bench-results/`, in a file named after the date and time. Git ignores
   this folder.
5. Stops the server, even if the benchmark failed.

To see whether a change made rcache faster or slower, run it before and after, and compare the two
files. Options are passed on to `rcache-benchmark`, except the port, which the script sets:

```text
$ ./bench.sh -c 100 -n 500000 -t set,get
```

To measure a server that is already running, such as Redis or Valkey, run the benchmark directly
after `bench.sh` has built it:

```text
$ target/release/rcache-benchmark --port 6379
```

## Benchmark options

| Option                | Default       | Meaning                                      |
|-----------------------|---------------|----------------------------------------------|
| `-p`, `--port PORT`   | `6379`        | The port to connect to                       |
| `-c`, `--clients N`   | `50`          | Clients connected at the same time           |
| `-n`, `--requests N`  | `100000`      | Requests in each test, shared by all clients |
| `-d`, `--data-size N` | `3`           | Size of each `SET` value in bytes            |
| `-r`, `--keyspace N`  | `100000`      | Number of different keys                     |
| `-t`, `--tests LIST`  | `set,get,del` | Tests to run, separated by commas            |

Clients, requests and keyspace must be at least 1. The host is always `127.0.0.1`, as in the CLI.

## How a test runs

Tests run one after another, always in the order `SET`, `GET`, `DEL`. For each one:

1. Start one thread for each client. Each opens its own connection.
2. Wait until every client is connected, then start the clock. Connecting is not measured.
3. Each client sends one request, waits for the reply, records how long it took, and repeats
   until its share of the requests is done.
4. Stop the clock when the last client finishes.
5. Combine the times from all clients and print the result.

If the server cannot be reached, a connection drops or a reply is an error, the benchmark prints
the error and exits with a code that is not `0`. It prints no result for that test.

## Keys

Keys look like `key:000000000042`. Requests are numbered across all clients, and request `i` uses
key `i` modulo the keyspace. With the defaults, `SET` creates 100,000 keys, `GET` finds every one
and `DEL` removes every one.

- If there are fewer requests than keys, only the first keys are used.
- If there are more requests than keys, keys are used again, so many `DEL` requests find nothing.
- `-t get` or `-t del` alone uses whatever is on the server. Missing keys are not an error.

The benchmark overwrites and deletes keys with these names, so do not run it against a server
whose data matters.

## Results

Each test prints its throughput and latency. The numbers here only show the format:

```text
====== SET ======
  100000 requests completed in 1.25 seconds
  50 parallel clients
  3 bytes payload

  throughput: 80000.00 requests per second
  latency (ms):
         avg       min       p50       p95       p99       max
       0.610     0.050     0.580     0.950     1.400     4.200
```

- **Throughput:** requests divided by the time between starting and stopping the clock.
- **Latency:** the time from sending a request to having its whole reply. `p99` is the time that
  99% of requests did not exceed.

The benchmark and server share one computer and compete for its CPU cores. Results are useful for
comparing versions on the same computer, not as absolute numbers.

## Benchmark files

| File           | Contents                                                               |
|----------------|------------------------------------------------------------------------|
| `main.rs`      | Reads `BenchmarkArgs`, runs each test, sets the exit code              |
| `args.rs`      | `BenchmarkArgs`, and the types for its options                         |
| `operation.rs` | `Operation`: `Set`, `Get` or `Del`; builds the `Command` for a request |
| `runner.rs`    | `run_test`: starts the clients, times one test, returns a `TestResult` |
| `latency.rs`   | `LatencySummary`: average, minimum, percentiles and maximum            |
| `report.rs`    | Turns a `TestResult` into the text to print                            |

## Main benchmark structs

```rust
// args.rs
pub(crate) struct BenchmarkArgs {
    pub(crate) port: Port,
    pub(crate) clients: ClientCount,
    pub(crate) requests: RequestCount,
    pub(crate) data_size: DataSize,
    pub(crate) keyspace: KeyspaceSize,
    pub(crate) tests: Vec<Operation>,
}

// latency.rs
pub(crate) struct LatencySummary {
    average: Duration,
    minimum: Duration,
    p50: Duration,
    p95: Duration,
    p99: Duration,
    maximum: Duration,
}

// runner.rs: the outcome of one test
pub(crate) struct TestResult {
    operation: Operation,
    elapsed: Duration,
    latency: LatencySummary,
}
```

Only `runner.rs` uses threads and the network, through `Client` from `common`.

## Decisions

- **One thread for each benchmark client:** simple, and fine for the default 50. Thousands of
  clients would need Tokio.
- **Benchmark keys in order, not random:** `DEL` has real keys to delete, and every run does the
  same work. `redis-benchmark` uses one key by default, or random keys with `-r`.
- **Benchmark keeps every request's time in memory:** gives exact percentiles without another
  crate, at about 16 bytes for each request.
- **Benchmarks run by hand, not in `cargo test`:** they are slow, and the numbers change from run to
  run, so a speed check would sometimes fail for no reason.
- **No pipelining:** each client waits for a reply before sending its next request. The server
  accepts several requests at once, but `Client` sends one command at a time. An option like `-P`
  in `redis-benchmark` can be added later.
