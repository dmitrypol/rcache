//! Converts commands and replies to and from RESP2.
//!
//! Commands are decoded one word at a time instead of as one array. `redis-protocol` decodes
//! arrays recursively, so a client sending deeply nested arrays could crash the server.

use redis_protocol::resp2::decode;
use redis_protocol::resp2::encode;
use redis_protocol::resp2::types::{OwnedFrame, Resp2Frame};

use crate::commands::{Command, Value, Word};
use crate::errors::Error;

const ARRAY_PREFIX: u8 = b'*';
const BULK_STRING_PREFIX: u8 = b'$';
const LINE_END: &[u8] = b"\r\n";
const OK: &[u8] = b"OK";
/// Long enough for `*`, any 64-bit count and the line end.
const MAX_ARRAY_HEADER_LENGTH: usize = 32;

/// Something decoded from the start of a buffer.
#[derive(Debug, PartialEq, Eq)]
pub struct Decoded<T> {
    pub item: T,
    /// How many bytes of the buffer the item used.
    pub consumed: usize,
}

/// What the server answers to a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Ok,
    Value(Value),
    Nil,
    Integer(i64),
    Error(String),
}

impl From<Error> for Reply {
    fn from(error: Error) -> Self {
        Self::Error(error.to_string())
    }
}

pub fn encode_command(command: &Command) -> Vec<u8> {
    let words = command.to_words();
    let frames = words.into_iter().map(OwnedFrame::BulkString).collect();
    encode_frame(&OwnedFrame::Array(frames))
}

/// Decodes the words of one command, ready for `Command::parse`.
/// Returns `None` if the buffer does not hold a complete command yet.
pub fn decode_command_words(buffer: &[u8]) -> Result<Option<Decoded<Vec<Word>>>, Error> {
    let Some(header) = decode_array_header(buffer)? else {
        return Ok(None);
    };

    let mut consumed = header.consumed;
    let mut words = Vec::new();
    for _ in 0..header.item {
        let Some(word) = decode_word(&buffer[consumed..])? else {
            return Ok(None);
        };
        consumed += word.consumed;
        words.push(word.item);
    }
    Ok(Some(Decoded {
        item: words,
        consumed,
    }))
}

pub fn encode_reply(reply: &Reply) -> Vec<u8> {
    let frame = match reply {
        Reply::Ok => OwnedFrame::SimpleString(OK.to_vec()),
        Reply::Value(value) => OwnedFrame::BulkString(value.as_bytes().to_vec()),
        Reply::Nil => OwnedFrame::Null,
        Reply::Integer(number) => OwnedFrame::Integer(*number),
        Reply::Error(message) => OwnedFrame::Error(to_single_line(message)),
    };
    encode_frame(&frame)
}

/// Returns `None` if the buffer does not hold a complete reply yet.
pub fn decode_reply(buffer: &[u8]) -> Result<Option<Decoded<Reply>>, Error> {
    // rcache never replies with an array, and decoding nested ones is not safe.
    if buffer.first() == Some(&ARRAY_PREFIX) {
        return Err(Error::InvalidResp);
    }
    let Some(frame) = decode_frame(buffer)? else {
        return Ok(None);
    };

    let reply = match frame.item {
        OwnedFrame::SimpleString(text) if text == OK => Reply::Ok,
        OwnedFrame::BulkString(bytes) => Reply::Value(bytes.into()),
        OwnedFrame::Null => Reply::Nil,
        OwnedFrame::Integer(number) => Reply::Integer(number),
        OwnedFrame::Error(message) => Reply::Error(message),
        _ => return Err(Error::InvalidResp),
    };
    Ok(Some(Decoded {
        item: reply,
        consumed: frame.consumed,
    }))
}

fn encode_frame(frame: &OwnedFrame) -> Vec<u8> {
    let integers_as_strings = false;
    let mut buffer = vec![0; frame.encode_len(integers_as_strings)];
    encode::encode(&mut buffer, frame, integers_as_strings)
        .expect("the buffer is exactly as long as the encoded frame");
    buffer
}

/// Decodes the number of words from a header such as `*3\r\n`.
fn decode_array_header(buffer: &[u8]) -> Result<Option<Decoded<usize>>, Error> {
    if !starts_with_prefix(buffer, ARRAY_PREFIX)? {
        return Ok(None);
    }

    let header_length = buffer.len().min(MAX_ARRAY_HEADER_LENGTH);
    let header = &buffer[..header_length];
    let line_end = header
        .windows(LINE_END.len())
        .position(|bytes| bytes == LINE_END);
    let Some(line_end) = line_end else {
        let is_too_long = header_length == MAX_ARRAY_HEADER_LENGTH;
        return if is_too_long {
            Err(Error::InvalidResp)
        } else {
            Ok(None)
        };
    };

    let digits = str::from_utf8(&header[1..line_end]).map_err(|_| Error::InvalidResp)?;
    let word_count = digits.parse().map_err(|_| Error::InvalidResp)?;
    if word_count == 0 {
        return Err(Error::InvalidResp);
    }
    Ok(Some(Decoded {
        item: word_count,
        consumed: line_end + LINE_END.len(),
    }))
}

fn decode_word(buffer: &[u8]) -> Result<Option<Decoded<Word>>, Error> {
    if !starts_with_prefix(buffer, BULK_STRING_PREFIX)? {
        return Ok(None);
    }
    let Some(frame) = decode_frame(buffer)? else {
        return Ok(None);
    };
    let OwnedFrame::BulkString(word) = frame.item else {
        return Err(Error::InvalidResp);
    };
    Ok(Some(Decoded {
        item: word,
        consumed: frame.consumed,
    }))
}

/// Returns false if the buffer is empty, and an error if it starts with something else.
fn starts_with_prefix(buffer: &[u8], prefix: u8) -> Result<bool, Error> {
    match buffer.first() {
        None => Ok(false),
        Some(&first) if first == prefix => Ok(true),
        Some(_) => Err(Error::InvalidResp),
    }
}

fn decode_frame(buffer: &[u8]) -> Result<Option<Decoded<OwnedFrame>>, Error> {
    let decoded = decode::decode(buffer).map_err(|_| Error::InvalidResp)?;
    Ok(decoded.map(|(item, consumed)| Decoded { item, consumed }))
}

/// A line end inside an error message would end the RESP error early.
fn to_single_line(message: &str) -> String {
    message.replace(['\r', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET_FOO_BAR: &[u8] = b"*3\r\n$3\r\nset\r\n$3\r\nfoo\r\n$3\r\nbar\r\n";

    fn words(texts: &[&str]) -> Vec<Word> {
        texts.iter().map(|text| text.as_bytes().to_vec()).collect()
    }

    #[test]
    fn encodes_command() {
        let command = Command::parse(words(&["SET", "foo", "bar"])).unwrap();
        assert_eq!(encode_command(&command), SET_FOO_BAR);
    }

    #[test]
    fn decodes_only_the_first_command() {
        let buffer = [SET_FOO_BAR, b"*1\r\n"].concat();
        let decoded = decode_command_words(&buffer).unwrap().unwrap();

        assert_eq!(decoded.item, words(&["set", "foo", "bar"]));
        assert_eq!(decoded.consumed, SET_FOO_BAR.len());
    }

    #[test]
    fn waits_for_the_rest_of_a_command() {
        for length in 0..SET_FOO_BAR.len() {
            let decoded = decode_command_words(&SET_FOO_BAR[..length]);
            assert_eq!(decoded, Ok(None), "with {length} bytes");
        }
    }

    #[test]
    fn rejects_invalid_commands() {
        let invalid: [&[u8]; 9] = [
            b"GET foo\r\n",
            b"$3\r\nget\r\n",
            b"*0\r\n",
            b"*-1\r\n",
            b"*x\r\n",
            b"*1\r\n:1\r\n",
            b"*1\r\n$-1\r\n",
            b"*1\r\n$-5\r\n",
            b"*00000000000000000000000000000000000001",
        ];
        for buffer in invalid {
            let text = String::from_utf8_lossy(buffer);
            assert_eq!(
                decode_command_words(buffer),
                Err(Error::InvalidResp),
                "for {text:?}"
            );
        }
    }

    #[test]
    fn rejects_deeply_nested_arrays() {
        let nested = b"*1\r\n".repeat(200_000);

        assert_eq!(decode_command_words(&nested), Err(Error::InvalidResp));
        assert_eq!(decode_reply(&nested), Err(Error::InvalidResp));
    }

    #[test]
    fn converts_replies_both_ways() {
        let cases: [(Reply, &[u8]); 6] = [
            (Reply::Ok, b"+OK\r\n"),
            (Reply::Value(b"bar".to_vec().into()), b"$3\r\nbar\r\n"),
            (Reply::Value(Vec::new().into()), b"$0\r\n\r\n"),
            (Reply::Nil, b"$-1\r\n"),
            (Reply::Integer(2), b":2\r\n"),
            (Error::InvalidResp.into(), b"-ERR Protocol error\r\n"),
        ];
        for (reply, encoded) in cases {
            let decoded = Decoded {
                item: reply.clone(),
                consumed: encoded.len(),
            };
            assert_eq!(encode_reply(&reply), encoded);
            assert_eq!(decode_reply(encoded), Ok(Some(decoded)));
        }
    }

    #[test]
    fn waits_for_the_rest_of_a_reply() {
        assert_eq!(decode_reply(b"$3\r\nba"), Ok(None));
    }

    #[test]
    fn error_reply_stays_on_one_line() {
        let reply = Error::UnknownCommand("a\r\n+OK".to_string()).into();
        assert_eq!(encode_reply(&reply), b"-ERR unknown command 'a  +OK'\r\n");
    }
}
