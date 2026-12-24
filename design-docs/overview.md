# rcache design overview

Status: V1 is implemented, except the benchmark, which is only designed so far

rcache is an in-memory cache server and CLI written in Rust. It speaks RESP, the Redis protocol.

V1 is a prototype for practice, so the simplest option that works wins.

## Design docs

This page covers the whole project. Each crate's own design is in its own file:

| File                         | Contents                                                        |
|------------------------------|-----------------------------------------------------------------|
| [common.md](common.md)       | Shared files, `Client`, the command list, replies and errors    |
| [server.md](server.md)       | Connections, threads, storage, files and main structs           |
| [cli.md](cli.md)             | Single command and interactive modes, files and main structs    |
| [benchmark.md](benchmark.md) | How speed is measured, options, results, files and main structs |

## Goals

- A basic async server that existing Redis clients can talk to.
- Three commands on string values: `SET`, `GET` and `DEL`.
- A CLI that runs those commands, either one at a time or in an interactive session.
- A benchmark that measures how fast the server runs those commands.

## Non-goals

- **Replication:** no need to copy data to another server.
- **Clustering:** rcache runs as a single node.
- **Persistence:** data lives in memory only and is lost on restart.
- **Expiration and eviction:** keys stay until they are deleted or the server stops.
- **Memory limits:** nothing special happens when memory is full.
- **Other protocols:** RESP2 is the only protocol.
- **Other data types:** no lists, hashes, sets and so on.

## Architecture

This repository is one Cargo workspace with five member crates.
Each crate is a folder of the same name, with its own `Cargo.toml`:

```text
rcache/
  Cargo.toml       workspace: lists the five members and shared settings
  server/          binary crate
    Cargo.toml
    src/main.rs
  cli/             binary crate
    Cargo.toml
    src/main.rs
  benchmark/       binary crate
    Cargo.toml
    src/main.rs
  common/          library crate, used by server, cli and benchmark
    Cargo.toml
    src/lib.rs
  integ-tests/     tests only, no business logic
    Cargo.toml
    tests/
```

| Crate         | Role                                            | Main dependencies                    |
|---------------|-------------------------------------------------|--------------------------------------|
| `server`      | Manages connections, runs commands              | `common`, `tokio`, `dashmap`, `clap` |
| `cli`         | Reads commands, sends them, prints replies      | `common`, `rustyline`, `clap`        |
| `benchmark`   | Sends many commands and measures the speed      | `common`, `clap`                     |
| `common`      | Shared configuration, commands, RESP and client | `redis-protocol`                     |
| `integ-tests` | Runs the built executables and checks them      | None                                 |

Only `common` depends on `redis-protocol`, so all the executables encode and decode the same way.
`common` does not depend on Tokio. Its only networking is the blocking `Client`, which the CLI and
benchmark share. The server does not use it.

### Dependency rule

```text
server ─────┐
cli ────────┼──> common
benchmark ──┘
```

| Crate         | May depend on | Must never depend on  |
|---------------|---------------|-----------------------|
| `server`      | `common`      | `cli`, `benchmark`    |
| `cli`         | `common`      | `server`, `benchmark` |
| `benchmark`   | `common`      | `server`, `cli`       |
| `common`      | None of them  | Any other member      |
| `integ-tests` | None of them  | Any other member      |

- The rule covers tests as well as the main code.
- `integ-tests` only runs the built executables. No other crate depends on it.
- `server`, `cli` and `benchmark` share code only through the public API of `common`. They never
  include each other's files by path.
- At run time, `cli` and `benchmark` communicate with `server` only by RESP over TCP.
- Code that two of them need moves to `common`. It is never copied or imported from another crate.

Cargo helps enforce this: a crate can only import what its own `Cargo.toml` lists. Adding `server`,
`cli` or `benchmark` as a dependency of another crate breaks the rule.

This keeps it easy to move each crate to its own repository later.

### Executables

| Crate       | Executable         |
|-------------|--------------------|
| `server`    | `rcache-server`    |
| `cli`       | `rcache-cli`       |
| `benchmark` | `rcache-benchmark` |

The names are set in each crate's `Cargo.toml`. Cargo builds them into the shared `target/debug`
folder. `build.sh` builds the workspace and copies them to the project root, where git ignores
them, so they can be run as `./rcache-server`, `./rcache-cli` and `./rcache-benchmark`.

`build.sh` makes debug builds. `bench.sh` makes its own optimized builds in `target/release`, and
runs the benchmark with them. See [benchmark.md](benchmark.md#benchsh).

## Command-line options

The server and CLI accept one option, parsed with `clap`. The benchmark has the same
`--port` and several more, listed in [benchmark.md](benchmark.md).

| Option              | Default | Server               | CLI                   |
|---------------------|---------|----------------------|-----------------------|
| `-p`, `--port PORT` | `6379`  | The port to listen on | The port to connect to |

The host is always `127.0.0.1`; there is no option for it. `clap` adds `--help` by itself, and
prints an error and exits if the port is not valid.

Each crate has its own struct, in its own `args.rs`: `ServerArgs` and `CliArgs`. `Port` and
`DEFAULT_PORT` come from `common`, which does not depend on `clap`.

## Testing

| Kind              | Where                                | What it checks                     |
|-------------------|--------------------------------------|------------------------------------|
| Unit tests        | Inside every crate but `integ-tests` | One crate's own logic              |
| Integration tests | The separate `integ-tests` crate     | The real executables, run together |
| Benchmark         | `bench.sh`                           | How fast the server is             |

`cargo test --workspace` runs the unit and integration tests. The benchmark is run by hand.

### Unit tests

Each crate tests its own code, without starting the other executable:

- **`common`:** parsing commands and ports, error messages, and converting commands and replies to
  and from RESP.
- **`server`:** running commands against the store.
- **`cli`:** parsing options, splitting typed lines into words, and formatting replies.
- **`benchmark`:** reading options, choosing keys, sharing requests between clients, calculating
  percentiles and formatting results.

### Integration tests

`integ-tests` contains only tests and the helpers they need. It has no business logic and does not
import any other member. It uses the executables the way a person would:

1. Run `build.sh` once, so the tests always use the current code.
2. Start `./rcache-server --port 0`. Port `0` asks the operating system for any free port.
3. Read the actual port from the server's first line of output: `Listening on 127.0.0.1:PORT`.
4. Run `./rcache-cli --port PORT` with a command, and check its output and exit code.
5. Stop the server, even if the test failed.

Each test starts its own server, so tests share no data and can run at the same time.

They cover:

- `SET`, `GET` and `DEL`, including missing keys and several keys in one `DEL`.
- Large values.
- Interactive mode, by sending lines to the CLI's standard input, and its saved history.
- Error messages for invalid commands, and for a server that is not running.
- Several clients at once, and one client disconnecting without affecting the others.
- Invalid commands and invalid RESP reaching the server. The CLI refuses to send these, so the
  tests send the bytes over a plain `TcpStream`.
- A small benchmark run: every test reports the right number of requests, `DEL` leaves no keys
  behind, and a server that is not running gives an error. Speed is never checked, because it
  differs between computers.
- Several commands sent together, and one command arriving in small pieces.

## Decisions

- **Separate crates, with the executables depending only on `common`:** clear boundaries now, and
  easier to split into separate repositories later.
- **Port option, parsed with `clap`:** the server and CLI can use another port, for example in
  tests. `clap` provides defaults, help and error messages.
- **Integration tests in their own crate:** they test what users run, and keep the other
  crates independent of each other.
- **Default port 6379:** the standard Redis port, so clients connect without extra settings.
- **Host `127.0.0.1`:** local connections only, because there is no authentication.

## Open questions

None for V1.
