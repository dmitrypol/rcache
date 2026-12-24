//! Turns replies into the text to print, in the style of redis-cli.

use common::commands::Value;
use common::protocol::Reply;

pub(crate) fn format_reply(reply: &Reply) -> String {
    match reply {
        Reply::Ok => "OK".to_string(),
        Reply::Value(value) => format_value(value),
        Reply::Nil => "(nil)".to_string(),
        Reply::Integer(number) => format!("(integer) {number}"),
        Reply::Error(message) => format!("(error) {message}"),
    }
}

/// Quotes the value and escapes special characters, so it always prints on one line.
fn format_value(value: &Value) -> String {
    let bytes = value.as_bytes();
    match str::from_utf8(bytes) {
        Ok(text) => format!("{text:?}"),
        Err(_) => format!("\"{}\"", bytes.escape_ascii()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(bytes: &[u8]) -> Reply {
        Reply::Value(bytes.to_vec().into())
    }

    #[test]
    fn formats_each_reply() {
        assert_eq!(format_reply(&Reply::Ok), "OK");
        assert_eq!(format_reply(&Reply::Nil), "(nil)");
        assert_eq!(format_reply(&Reply::Integer(2)), "(integer) 2");
        assert_eq!(
            format_reply(&Reply::Error("ERR no".to_string())),
            "(error) ERR no"
        );
        assert_eq!(format_reply(&value(b"bar")), r#""bar""#);
    }

    #[test]
    fn escapes_special_characters() {
        assert_eq!(format_reply(&value(b"a \"b\"\n")), r#""a \"b\"\n""#);
        assert_eq!(format_reply(&value(&[b'a', 255])), r#""a\xff""#);
    }
}
