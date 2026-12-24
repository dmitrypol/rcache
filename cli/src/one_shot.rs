//! Single command mode.

use std::io;

use common::client::Client;
use common::commands::{Command, Word};
use common::config::Port;
use common::protocol::Reply;

/// Connects only if the command is valid. An invalid one gives an error reply.
pub(crate) fn run(port: Port, words: Vec<String>) -> io::Result<Reply> {
    let words = words.into_iter().map(Word::from).collect();
    let command = match Command::parse(words) {
        Ok(command) => command,
        Err(error) => return Ok(error.into()),
    };

    let mut client = Client::connect(port)?;
    client.send(&command)
}
