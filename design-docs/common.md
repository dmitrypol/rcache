# Common design

Part of the [rcache design](overview.md).

`common` is a library crate. It has a `lib.rs` instead of a `main.rs`, so it does not build an
executable and cannot be run by itself. `server`, `cli` and `benchmark` import it.

It holds everything the executables must agree on, and the client that two of them share:

| File          | Contents                                                              |
|---------------|-----------------------------------------------------------------------|
| `lib.rs`      | Makes the files below available to the other crates, no logic         |
| `config.rs`   | The `Port` type, default port `6379` and host `127.0.0.1`             |
| `commands.rs` | The `Command` enum: `Set`, `Get`, `Del`; `Key`, `Value` and `Word`    |
| `errors.rs`   | The `Error` enum: all errors in the Errors section, with messages     |
| `protocol.rs` | `Reply` and `Decoded`; converts commands and replies to and from RESP |
| `client.rs`   | `Client`: connects, sends a `Command`, returns the `Reply`            |

`Reply` is what the server answers: `Ok`, `Value`, `Nil`, `Integer` or `Error`.

`Word` is one part of a command, such as its name or a key, as bytes. `Decoded` is something read
from the start of a buffer, with the number of bytes it used.

Commands are decoded one word at a time, not as a whole array. `redis-protocol` decodes arrays
recursively, so a client sending deeply nested arrays could otherwise crash the server.

`Client` is one blocking connection to the server. The server does not use it:

```rust
pub struct Client {
    stream: TcpStream, // std::net, blocking
    buffer: Vec<u8>,   // bytes received but not yet parsed
}
```

Code that only one crate needs stays in that crate.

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

## Decisions

- **RESP:** existing Redis clients work with rcache, and there is no protocol to design.
- **RESP2 only:** simpler than supporting RESP3 as well, and enough for string values.
- **`redis-protocol` crate, in `common`:** avoids writing and maintaining a RESP parser.
- **Commands in `common`:** the CLI can reject mistakes early, using the same rules as the server.
- **Several keys per `DEL`:** one command can delete many keys, as in Redis.
- **Blocking `Client` in `common`:** the CLI and each benchmark client wait for every reply anyway,
  so they do not need Tokio, and neither has its own copy.
