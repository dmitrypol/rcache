# Server design

Part of the [rcache design](overview.md).

1. Listen on the default host from `common` and the port from `ServerArgs`. Print
   `Listening on 127.0.0.1:PORT` with the actual port.
2. Accept each connection and handle it in its own Tokio task.
3. Read bytes from the client and add them to the connection's buffer.
4. Take every complete command from the buffer. Run each one against the shared store, or turn it
   into an error reply if it is invalid. An incomplete command stays in the buffer.
5. Write all the replies together, in order.
6. Repeat from step 3 until the client disconnects or sends invalid RESP.

So a client can send several commands without waiting for each reply (pipelining).

One client's bad input or disconnect must not affect the others. If accepting a connection
fails, the server prints the error, waits 100 ms and tries again.

## Server files

| File            | Contents                                                              |
|-----------------|-----------------------------------------------------------------------|
| `main.rs`       | Reads `ServerArgs`, starts the `Server`, prints its address or error  |
| `args.rs`       | `ServerArgs`                                                          |
| `server.rs`     | `Server`: listens, and starts a Tokio task for each connection        |
| `connection.rs` | `Connection`: reads commands from one client and writes the replies   |
| `executor.rs`   | `execute`: runs one `Command` against the `Store`, returns a `Reply`  |
| `store.rs`      | `Store`: the data, with `set`, `get` and `delete`                     |

## Main server structs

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

## Threads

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

## Storage

The store is one `DashMap`, in `server/src/store.rs`. Every connection has an `Arc` pointing to
the same store. Threads explains how they use it at the same time.

One `DEL` can delete several keys: `DEL a b c` removes all three and replies with `3`.

## Server options

The server has one option, `--port`, described in the
[overview](overview.md#command-line-options). Its struct is in `server/src/args.rs`:

```rust
#[derive(Parser)]
pub(crate) struct ServerArgs {
    /// Port to listen on; 0 picks any free port
    #[arg(short, long, default_value_t = DEFAULT_PORT)]
    pub(crate) port: Port,
}
```

## Decisions

- **Tokio, in the server only:** handles many connections without a thread for each one, and
  uses all CPU cores.
- **`DashMap` for storage:** clients can work on different keys at once, with no locking code
  of our own.
