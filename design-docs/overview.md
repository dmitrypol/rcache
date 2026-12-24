# rcache design overview

Status: V1 is implemented

rcache is an in-memory cache server and CLI written in Rust. It speaks RESP, the Redis protocol.

V1 is a prototype for practice, so the simplest option that works wins.

## Design docs

This page covers the whole project. Each crate's own design is in its own file:

| File                   | Contents                                                       |
|------------------------|----------------------------------------------------------------|
| [common.md](common.md) | Shared files, the command list, replies and errors             |
| [server.md](server.md) | Connections, threads, storage, files and main structs          |
| [cli.md](cli.md)       | Single command and interactive modes, files and main structs   |

## Goals

- A basic async server that existing Redis clients can talk to.
- Three commands on string values: `SET`, `GET` and `DEL`.
- A CLI that runs those commands, either one at a time or in an interactive session.

## Non-goals

- **Replication:** no need to copy data to another server.
- **Clustering:** rcache runs as a single node.
- **Persistence:** data lives in memory only and is lost on restart.
- **Expiration and eviction:** keys stay until they are deleted or the server stops.
- **Memory limits:** nothing special happens when memory is full.
- **Other protocols:** RESP2 is the only protocol.
- **Other data types:** no lists, hashes, sets and so on.

## Architecture

This repository is one Cargo workspace with four member crates.
Each crate is a folder of the same name, with its own `Cargo.toml`:

```text
rcache/
  Cargo.toml       workspace: lists the four members and shared settings
  server/          binary crate
    Cargo.toml
    src/main.rs
  cli/             binary crate
    Cargo.toml
    src/main.rs
  common/          library crate, used by server and cli
    Cargo.toml
    src/lib.rs
  integ-tests/     tests only, no business logic
    Cargo.toml
    tests/
```

| Crate         | Role                                       | Main dependencies                    |
|---------------|--------------------------------------------|--------------------------------------|
| `server`      | Manages connections, runs commands         | `common`, `tokio`, `dashmap`, `clap` |
| `cli`         | Reads commands, sends them, prints replies | `common`, `rustyline`, `clap`        |
| `common`      | Shared configuration, commands and RESP    | `redis-protocol`                     |
| `integ-tests` | Runs the built executables and checks them | None                                 |

Only `common` depends on `redis-protocol`, so the server and CLI encode and decode the same way.
`common` does no networking itself and does not depend on Tokio.

### Dependency rule

```text
server ──> common <── cli
```

| Crate         | May depend on | Must never depend on      |
|---------------|---------------|---------------------------|
| `server`      | `common`      | `cli`                     |
| `cli`         | `common`      | `server`                  |
| `common`      | Neither       | `server`, `cli`           |
| `integ-tests` | None of them  | `server`, `cli`, `common` |

- The rule covers tests as well as the main code.
- `integ-tests` only runs the built executables. No other crate depends on it.
- `server` and `cli` share code only through the public API of `common`. They never include each
  other's files by path.
- At run time, `server` and `cli` communicate only by RESP over TCP.
- Code that both need moves to `common`. It is never copied or imported from the other crate.

Cargo helps enforce this: a crate can only import what its own `Cargo.toml` lists. Adding `server`
or `cli` as a dependency of another crate breaks the rule.

This keeps it easy to move each crate to its own repository later.

### Executables

| Crate    | Executable      |
|----------|-----------------|
| `server` | `rcache-server` |
| `cli`    | `rcache-cli`    |

The names are set in each crate's `Cargo.toml`. Cargo builds both into the shared `target/debug`
folder. `build.sh` builds the workspace and copies them to the project root, where git ignores
them, so they can be run as `./rcache-server` and `./rcache-cli`.

## Command-line options

Both executables accept one option, parsed with `clap`:

| Option              | Default | Server               | CLI                   |
|---------------------|---------|----------------------|-----------------------|
| `-p`, `--port PORT` | `6379`  | The port to listen on | The port to connect to |

The host is always `127.0.0.1`; there is no option for it. `clap` adds `--help` by itself, and
prints an error and exits if the port is not valid.

Each crate has its own struct, in its own `args.rs`: `ServerArgs` and `CliArgs`. `Port` and
`DEFAULT_PORT` come from `common`, which does not depend on `clap`.

## Testing

| Kind              | Where                              | What it checks                       |
|-------------------|------------------------------------|--------------------------------------|
| Unit tests        | Inside `server`, `cli`, `common`   | One crate's own logic                |
| Integration tests | The separate `integ-tests` crate   | The real executables, run together   |

`cargo test --workspace` runs both kinds.

### Unit tests

Each crate tests its own code, without starting the other executable:

- **`common`:** parsing commands and ports, error messages, and converting commands and replies to
  and from RESP.
- **`server`:** running commands against the store.
- **`cli`:** parsing options, splitting typed lines into words, and formatting replies.

### Integration tests

`integ-tests` contains only tests and the helpers they need. It has no business logic and does not
import `server`, `cli` or `common`. It uses the executables the way a person would:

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
- Several commands sent together, and one command arriving in small pieces.

## Decisions

- **Separate crates, with `server` and `cli` depending only on `common`:** clear boundaries now, and
  easier to split into separate repositories later.
- **Port option, parsed with `clap`:** the server and CLI can use another port, for example in
  tests. `clap` provides defaults, help and error messages.
- **Integration tests in their own crate:** they test what users run, and keep `server` and
  `cli` independent of each other.
- **Default port 6379:** the standard Redis port, so clients connect without extra settings.
- **Host `127.0.0.1`:** local connections only, because there is no authentication.

## Open questions

None for V1.
