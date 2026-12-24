//! The operations that can be measured.

use std::fmt::{self, Display, Formatter};

use clap::ValueEnum;
use common::commands::{Command, Key, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Operation {
    Set,
    Get,
    Del,
}

impl Operation {
    /// In the order they run, so that `Get` and `Del` find the keys stored by `Set`.
    pub(crate) const ALL: [Self; 3] = [Self::Set, Self::Get, Self::Del];

    /// Only `Set` uses the value.
    pub(crate) fn command(self, key: Key, value: &Value) -> Command {
        match self {
            Self::Set => Command::Set {
                key,
                value: value.clone(),
            },
            Self::Get => Command::Get { key },
            Self::Del => Command::Del { keys: vec![key] },
        }
    }
}

impl Display for Operation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Set => "SET",
            Self::Get => "GET",
            Self::Del => "DEL",
        };
        formatter.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_each_command() {
        let key = Key::from(b"foo".to_vec());
        let value = Value::from(b"bar".to_vec());
        let set = Command::Set {
            key: key.clone(),
            value: value.clone(),
        };
        let get = Command::Get { key: key.clone() };
        let del = Command::Del {
            keys: vec![key.clone()],
        };

        assert_eq!(Operation::Set.command(key.clone(), &value), set);
        assert_eq!(Operation::Get.command(key.clone(), &value), get);
        assert_eq!(Operation::Del.command(key, &value), del);
    }
}
