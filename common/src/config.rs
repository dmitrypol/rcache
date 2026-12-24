//! Configuration shared by the server and cli.

use std::fmt::{self, Display, Formatter};
use std::net::Ipv4Addr;
use std::num::ParseIntError;
use std::str::FromStr;

pub const DEFAULT_HOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
pub const DEFAULT_PORT: Port = Port(6379);

/// A TCP port. As a listening port, 0 means any free port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port(u16);

impl Port {
    pub fn number(self) -> u16 {
        self.0
    }
}

impl From<u16> for Port {
    fn from(number: u16) -> Self {
        Self(number)
    }
}

impl FromStr for Port {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Self)
    }
}

impl Display for Port {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_port() {
        assert_eq!("7000".parse(), Ok(Port(7000)));
    }

    #[test]
    fn rejects_invalid_ports() {
        for text in ["", "abc", "-1", "65536"] {
            assert!(text.parse::<Port>().is_err(), "accepted {text:?}");
        }
    }

    #[test]
    fn displays_port_number() {
        assert_eq!(DEFAULT_PORT.to_string(), "6379");
    }
}
