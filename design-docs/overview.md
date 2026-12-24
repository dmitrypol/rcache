# rcache design overview

Status: draft

rcache is an in-memory cache server and CLI written in Rust. It speaks RESP, the Redis protocol.

V1 is a prototype for practice, so the simplest option that works wins.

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
| `server`      | Managed connections, runs commands         | `common`, `tokio`, `dashmap`, `clap` |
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

## Common

`common` is a library crate. It has a `lib.rs` instead of a `main.rs`, so it does not build an
executable and cannot be run by itself. `server` and `cli` import it.

It holds everything the server and CLI must agree on:

| File          | Contents                                                             |
|---------------|----------------------------------------------------------------------|
| `lib.rs`      | Makes the files below available to `server` and `cli`, no logic      |
| `config.rs`   | The `Port` type, default port `6379` and host `127.0.0.1`            |
| `commands.rs` | The `Command` enum: `Set`, `Get` and `Del`; `Key` and `Value` types  |
| `errors.rs`   | The `Error` enum: all errors in the Errors section, with messages    |
| `protocol.rs` | The `Reply` enum; converts commands and replies to and from RESP     |

`Reply` is what the server answers: `Ok`, `Value`, `Nil`, `Integer` or `Error`.

Commands are decoded one word at a time, not as a whole array. `redis-protocol` decodes arrays
recursively, so a client sending deeply nested arrays could otherwise crash the server.

Code that only one side needs stays in that side's crate.

## Commands

`common/src/commands.rs` defines each command and a parse function that turns words such as
`set foo bar` into a `Command`, or returns an error. Both sides use it:

- **CLI:** parses what the user typed. If it is invalid, such as `set foo` with no value,
  the CLI prints the error and sends nothing to the server.
- **Server:** parses what it receives, because other Redis clients can send anything.
  It then runs the command against the store, in `server/src/executor.rs`.

### Command list

V1 supports exactly these three commands:

| Command | Syntax              | What it does                  |
|---------|---------------------|-------------------------------|
| `SET`   | `SET key value`     | Stores a value under a key    |
| `GET`   | `GET key`           | Reads the value of a key      |
| `DEL`   | `DEL key [key ...]` | Deletes one or more keys      |

Command names are case-insensitive: `set` and `SET` are the same. Keys and values are
case-sensitive and can hold any bytes.

#### SET

- **Arguments:** exactly two, the key and the value. Redis options such as `EX` and `NX` are not
  supported.
- **Reply:** `OK`. An existing value is replaced.

#### GET

- **Arguments:** exactly one key.
- **Reply:** the value, or nil if the key does not exist.

#### DEL

- **Arguments:** one or more keys.
- **Reply:** the number of keys removed. Keys that do not exist are skipped and not counted.

### Examples

| Command         | RESP2 reply           | Shown by the CLI |
|-----------------|-----------------------|------------------|
| `SET foo bar`   | `+OK\r\n`             | `OK`             |
| `GET foo`       | `$3\r\nbar\r\n`       | `"bar"`          |
| `GET missing`   | `$-1\r\n`             | `(nil)`          |
| `DEL foo other` | `:1\r\n`              | `(integer) 1`    |

### Errors

Error messages follow Redis: the prefix `ERR`, then a short message. The CLI shows them after
`(error)`.

| Cause                     | Message                                            | Connection |
|---------------------------|----------------------------------------------------|------------|
| Unknown command           | `ERR unknown command 'foo'`                        | Stays open |
| Wrong number of arguments | `ERR wrong number of arguments for 'set' command`  | Stays open |
| Input is not valid RESP   | `ERR Protocol error`                               | Closed     |

All three are defined once, in `common/src/errors.rs`, so the CLI and server word them the same way:

```rust
pub enum Error {
    UnknownCommand(String),
    WrongArgumentCount(String), // the command name
    InvalidResp,
}
```

`commands.rs` returns the first two when parsing fails, and `protocol.rs` returns the third.

After invalid RESP the server cannot tell where the next command starts, so it replies and closes
the connection.

## Command-line options

Both executables accept one option, parsed with `clap`:

| Option              | Default | Server               | CLI                   |
|---------------------|---------|----------------------|-----------------------|
| `-p`, `--port PORT` | `6379`  | The port to listen on | The port to connect to |

The host is always `127.0.0.1`; there is no option for it. `clap` adds `--help` by itself, and
prints an error and exits if the port is not valid.

Each crate has its own struct, in its own `args.rs`:

```rust
// server/src/args.rs
#[derive(Parser)]
pub(crate) struct ServerArgs {
    /// Port to listen on
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,
}

// cli/src/args.rs
#[derive(Parser)]
pub(crate) struct CliArgs {
    /// Port to connect to
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,

    /// Command to run; leave out for interactive mode
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) command: Vec<String>,
}
```

`Port` and `DEFAULT_PORT` come from `common`, which does not depend on `clap`. In the CLI, options
go before the command: `rcache-cli --port 7000 set foo bar`. Everything after the command name
belongs to the command, so values such as `-5` work.

## Server

1. Listen on the default host from `common` and the port from `ServerArgs`. Print
   `Listening on 127.0.0.1:PORT` with the actual port.
2. Accept each connection and handle it in its own Tokio task.
3. Read bytes until there is a complete RESP frame.
4. Turn the frame into a command, or reply with an error.
5. Run the command against the shared store and write the reply.
6. Repeat from step 3 until the client disconnects or sends invalid RESP.

One client's bad input or disconnect must not affect the others.

### Server files

| File            | Contents                                                              |
|-----------------|-----------------------------------------------------------------------|
| `main.rs`       | Reads `ServerArgs`, starts the `Server`, nothing else                 |
| `args.rs`       | `ServerArgs`                                                          |
| `server.rs`     | `Server`: listens, and starts a Tokio task for each connection        |
| `connection.rs` | `Connection`: reads commands from one client and writes the replies   |
| `executor.rs`   | `execute`: runs one `Command` against the `Store`, returns a `Reply`  |
| `store.rs`      | `Store`: the data, with `set`, `get` and `delete`                     |

### Main server structs

```rust
// server.rs: one for the whole process
pub(crate) struct Server {
    listener: TcpListener,
    store: Arc<Store>,
}

// connection.rs: one for each connected client
pub(crate) struct Connection {
    stream: TcpStream,
    buffer: Vec<u8>, // bytes received but not yet parsed
    store: Arc<Store>,
}

// store.rs: one, shared by all connections
pub(crate) struct Store {
    entries: DashMap<Key, Value>,
}
```

Only `server.rs` and `connection.rs` use the network. Only `store.rs` uses `DashMap`, so the
storage can change without touching the rest.

### Threads

The server uses all CPU cores. `#[tokio::main]` starts Tokio's multi-threaded runtime, with one
worker thread for each core by default.

```text
client A ──> task A ──┐
client B ──> task B ──┼──> worker threads ──> one shared DashMap
client C ──> task C ──┘    (one per core)     (split into shards)
```

- **Tasks:** each connection is one Tokio task. Tasks are much cheaper than threads, so a few
  threads can serve many clients.
- **Waiting:** a task waiting for its client gives up its thread, so idle clients cost almost
  nothing.
- **Moving:** Tokio can move a task to another thread when one is busy and another is idle.
- **Order:** commands from one client run in the order they were sent. Commands from different
  clients can run at the same time, in any order.

`DashMap` makes this safe. It splits the data into shards, each with its own lock, and the hash of
a key decides its shard:

| Two commands at the same time     | What happens                           |
|-----------------------------------|----------------------------------------|
| Keys in different shards          | Both run, neither waits                |
| Same shard, both `GET`            | Both run, because reads share the lock |
| Same shard, with a `SET` or `DEL` | One waits briefly for the other        |

`DashMap` locks block the thread, so a lock is held only for one map operation and never across an
`.await`. `Store` ensures this: `get` returns a copy of the value, not a reference into the map.

This differs from Redis, which runs all commands on one thread.

### Storage

The store is one `DashMap`, in `server/src/store.rs`. Every connection has an `Arc` pointing to
the same store. Threads explains how they use it at the same time.

One `DEL` can delete several keys: `DEL a b c` removes all three and replies with `3`.

## CLI

The CLI has two modes, like `redis-cli`. Both connect to the default host from `common` and
the port from `CliArgs`, using a blocking `std::net::TcpStream`.

### Single command

Used when there is a command, such as `rcache-cli set foo bar`:

1. Read the command from `CliArgs`.
2. Parse it with `common`. If it is invalid, print the error and exit.
3. Connect, send the command, print the reply and exit.

The exit code is `0` if the command succeeded, and not `0` after any error.

### Interactive

Used when there is no command. The CLI keeps one connection open and runs commands in a loop:

```text
$ ./rcache-cli
127.0.0.1:6379> set foo "hello world"
OK
127.0.0.1:6379> get foo
"hello world"
127.0.0.1:6379> quit
```

1. Connect. If the server cannot be reached, print the error and exit.
2. Show the prompt and read a line. Quoted text counts as one word.
3. Parse it with `common`. If it is invalid, print the error and go back to step 2.
4. Send the command, print the reply and go back to step 2.

`quit`, `exit`, Ctrl-D or Ctrl-C ends the session. If the connection drops, print the error and
exit.

Line editing and history use the `rustyline` crate. The up and down arrows move through earlier
commands. History is saved in `~/.rcache_history`, so it is still there next time.

### CLI files

| File          | Contents                                                               |
|---------------|------------------------------------------------------------------------|
| `main.rs`     | Reads `CliArgs`, picks the mode, sets the exit code                    |
| `args.rs`     | `CliArgs`                                                              |
| `client.rs`   | `Client`: connects, sends a `Command`, returns the `Reply`             |
| `one_shot.rs` | Single command mode                                                    |
| `repl.rs`     | `Repl`: interactive mode, with the prompt and history                  |
| `words.rs`    | `split_words`: splits a typed line into words, handling quotes         |
| `output.rs`   | Turns a `Reply` into the text to print                                 |

### Main CLI structs

```rust
// client.rs: one connection to the server, used by both modes
pub(crate) struct Client {
    stream: TcpStream, // std::net, blocking
    buffer: Vec<u8>,   // bytes received but not yet parsed
}

// repl.rs: one interactive session
pub(crate) struct Repl {
    client: Client,
    editor: DefaultEditor, // from rustyline
    prompt: String,
}
```

Only `client.rs` uses the network, and only `repl.rs` uses `rustyline`.

## Testing

| Kind              | Where                              | What it checks                       |
|-------------------|------------------------------------|--------------------------------------|
| Unit tests        | Inside `server`, `cli`, `common`   | One crate's own logic                |
| Integration tests | The separate `integ-tests` crate   | The real executables, run together   |

`cargo test --workspace` runs both kinds.

### Unit tests

Each crate tests its own code, without starting the other executable:

- **`common`:** parsing commands, and converting commands and replies to and from RESP.
- **`server`:** running commands against the store.
- **`cli`:** splitting typed lines into words, and formatting replies.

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
- Interactive mode, by sending lines to the CLI's standard input.
- Error messages for invalid commands, and for a server that is not running.
- Several clients at once, and one client disconnecting without affecting the others.
- Invalid commands and invalid RESP reaching the server. The CLI refuses to send these, so the
  tests send the bytes over a plain `TcpStream`.

## Decisions

- **RESP:** existing Redis clients work with rcache, and there is no protocol to design.
- **RESP2 only:** simpler than supporting RESP3 as well, and enough for string values.
- **`redis-protocol` crate, in `common`:** avoids writing and maintaining a RESP parser.
- **Tokio, in the server only:** handles many connections without a thread for each one, and
  uses all CPU cores.
- **Separate crates, with `server` and `cli` depending only on `common`:** clear boundaries now, and
  easier to split into separate repositories later.
- **Commands in `common`:** the CLI can reject mistakes early, using the same rules as the server.
- **`DashMap` for storage:** clients can work on different keys at once, with no locking code
  of our own.
- **Several keys per `DEL`:** one command can delete many keys, as in Redis.
- **Interactive CLI with `rustyline`:** feels like `redis-cli`, with line editing and history.
- **Blocking connection in the CLI:** it waits for each reply anyway, so it does not need Tokio.
- **Port option, parsed with `clap`:** the server and CLI can use another port, for example in
  tests. `clap` provides defaults, help and error messages.
- **Integration tests in their own crate:** they test what users run, and keep `server` and
  `cli` independent of each other.
- **Default port 6379:** the standard Redis port, so clients connect without extra settings.
- **Host `127.0.0.1`:** local connections only, because there is no authentication.

## Open questions

None for V1.
