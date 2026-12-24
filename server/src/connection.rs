//! Handles one connected client.

use std::io;
use std::sync::Arc;

use common::commands::{Command, Word};
use common::protocol::{self, Reply};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::executor;
use crate::store::Store;

const READ_SIZE: usize = 4096;

#[derive(Debug)]
pub(crate) struct Connection {
    stream: TcpStream,
    /// Bytes received but not yet decoded.
    buffer: Vec<u8>,
    store: Arc<Store>,
}

impl Connection {
    pub(crate) fn new(stream: TcpStream, store: Arc<Store>) -> Self {
        Self {
            stream,
            buffer: Vec::new(),
            store,
        }
    }

    /// Answers commands until the client disconnects or sends invalid RESP.
    pub(crate) async fn run(mut self) -> io::Result<()> {
        while self.read_more().await? {
            let (replies, is_valid) = self.run_buffered_commands();
            self.stream.write_all(&replies).await?;
            if !is_valid {
                return self.stream.shutdown().await;
            }
        }
        Ok(())
    }

    /// Returns false when the client has disconnected.
    async fn read_more(&mut self) -> io::Result<bool> {
        self.buffer.reserve(READ_SIZE);
        let read_count = self.stream.read_buf(&mut self.buffer).await?;
        Ok(read_count > 0)
    }

    /// Runs every complete command received so far, as clients may send several at once.
    /// Returns the encoded replies, and whether all the input was valid RESP.
    fn run_buffered_commands(&mut self) -> (Vec<u8>, bool) {
        let mut replies = Vec::new();
        let mut consumed = 0;

        let is_valid = loop {
            match protocol::decode_command_words(&self.buffer[consumed..]) {
                Ok(Some(decoded)) => {
                    consumed += decoded.consumed;
                    let reply = self.run_command(decoded.item);
                    replies.extend(protocol::encode_reply(&reply));
                }
                Ok(None) => break true,
                Err(error) => {
                    replies.extend(protocol::encode_reply(&error.into()));
                    break false;
                }
            }
        };

        self.buffer.drain(..consumed);
        (replies, is_valid)
    }

    fn run_command(&self, words: Vec<Word>) -> Reply {
        match Command::parse(words) {
            Ok(command) => executor::execute(command, &self.store),
            Err(error) => error.into(),
        }
    }
}
