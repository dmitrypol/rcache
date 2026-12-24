//! Errors shared by the server and cli, worded like Redis.

use std::error::Error as StdError;
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Holds the command name as it was received.
    UnknownCommand(String),
    /// Holds the command name in lowercase.
    WrongArgumentCount(String),
    InvalidResp,
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCommand(name) => write!(formatter, "ERR unknown command '{name}'"),
            Self::WrongArgumentCount(name) => {
                write!(
                    formatter,
                    "ERR wrong number of arguments for '{name}' command"
                )
            }
            Self::InvalidResp => write!(formatter, "ERR Protocol error"),
        }
    }
}

impl StdError for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_match_the_design() {
        let unknown = Error::UnknownCommand("foo".to_string());
        let wrong_count = Error::WrongArgumentCount("set".to_string());

        assert_eq!(unknown.to_string(), "ERR unknown command 'foo'");
        assert_eq!(
            wrong_count.to_string(),
            "ERR wrong number of arguments for 'set' command"
        );
        assert_eq!(Error::InvalidResp.to_string(), "ERR Protocol error");
    }
}
