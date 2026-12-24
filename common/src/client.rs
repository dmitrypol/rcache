//! A blocking connection to the server, shared by the cli and benchmark.

use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;

use crate::commands::Command;
use crate::config::{DEFAULT_HOST, Port};
use crate::protocol::{self, Reply};

const READ_SIZE: usize = 4096;

#[derive(Debug)]
pub struct Client {
    stream: TcpStream,
    /// Bytes received but not yet decoded.
    buffer: Vec<u8>,
}

impl Client {
    pub fn connect(port: Port) -> io::Result<Self> {
        let stream = TcpStream::connect((DEFAULT_HOST, port.number())).map_err(|error| {
            let message = format!("Could not connect to {DEFAULT_HOST}:{port}: {error}");
            io::Error::new(error.kind(), message)
        })?;
        Ok(Self {
            stream,
            buffer: Vec::new(),
        })
    }

    /// Sends one command and waits for its reply.
    pub fn send(&mut self, command: &Command) -> io::Result<Reply> {
        self.stream.write_all(&protocol::encode_command(command))?;
        loop {
            if let Some(reply) = self.take_reply()? {
                return Ok(reply);
            }
            self.read_more()?;
        }
    }

    /// Removes one reply from the buffer, if it is complete.
    fn take_reply(&mut self) -> io::Result<Option<Reply>> {
        let decoded = protocol::decode_reply(&self.buffer)
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        let Some(decoded) = decoded else {
            return Ok(None);
        };
        self.buffer.drain(..decoded.consumed);
        Ok(Some(decoded.item))
    }

    fn read_more(&mut self) -> io::Result<()> {
        let mut chunk = [0; READ_SIZE];
        let read_count = self.stream.read(&mut chunk)?;
        if read_count == 0 {
            let message = "Server closed the connection";
            return Err(io::Error::new(ErrorKind::UnexpectedEof, message));
        }
        self.buffer.extend_from_slice(&chunk[..read_count]);
        Ok(())
    }
}
