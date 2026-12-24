# CLI design

Part of the [rcache design](overview.md).

The CLI has two modes, like `redis-cli`. Both connect to the default host from `common` and
the port from `CliArgs`, using a blocking `std::net::TcpStream`.

## Single command

Used when there is a command, such as `rcache-cli set foo bar`:

1. Read the command from `CliArgs`.
2. Parse it with `common`. If it is invalid, print the error and exit.
3. Connect, send the command, print the reply and exit.

The exit code is `0` if the command succeeded, and not `0` after any error. Errors go to standard
error, after `(error)`.

## Interactive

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
2. Show the prompt, read a line and split it into words. Skip empty lines.
3. Parse the words with `common`. If they are invalid, print the error and go back to step 2.
4. Send the command, print the reply and go back to step 2.

`quit` or `exit`, in any case, Ctrl-D or Ctrl-C ends the session. If the connection
drops, print the error and exit.

Text in single or double quotes counts as one word. Double quotes also allow the escapes `\n`, `\r`,
`\t`, `\"` and `\\`. A quote that is not closed gives `(error) Unbalanced quotes`.

Line editing and history use the `rustyline` crate. The up and down arrows move through earlier
commands. History is saved in `~/.rcache_history`, so it is still there next time.

## Output

Both modes print replies in the style of `redis-cli`. Values are shown in double quotes with special
characters escaped, so each value stays on one line. Bytes that are not text are shown like `\xff`.

## CLI files

| File          | Contents                                                               |
|---------------|------------------------------------------------------------------------|
| `main.rs`     | Reads `CliArgs`, picks the mode, sets the exit code                    |
| `args.rs`     | `CliArgs`                                                              |
| `client.rs`   | `Client`: connects, sends a `Command`, returns the `Reply`             |
| `one_shot.rs` | Single command mode                                                    |
| `repl.rs`     | `Repl`: interactive mode, with the prompt and history                  |
| `words.rs`    | `split_words`: splits a typed line into words, handling quotes         |
| `output.rs`   | Turns a `Reply` into the text to print                                 |

## Main CLI structs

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

## CLI options

The CLI has the `--port` option, described in the
[overview](overview.md#command-line-options), and takes an optional command. Its struct is in
`cli/src/args.rs`:

```rust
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

Options go before the command: `rcache-cli --port 7000 set foo bar`. Everything after the command
name belongs to the command, so values such as `-5` work.

## Decisions

- **Interactive CLI with `rustyline`:** feels like `redis-cli`, with line editing and history.
- **Blocking connection in the CLI:** it waits for each reply anyway, so it does not need Tokio.
