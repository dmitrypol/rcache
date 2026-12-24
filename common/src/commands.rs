//! The commands rcache supports, and how they are parsed from words.

use crate::errors::Error;

const SET: &str = "set";
const GET: &str = "get";
const DEL: &str = "del";

/// One part of a command, such as its name or a key. Can hold any bytes.
pub type Word = Vec<u8>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(Vec<u8>);

impl Key {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl From<Word> for Key {
    fn from(word: Word) -> Self {
        Self(word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value(Vec<u8>);

impl Value {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl From<Word> for Value {
    fn from(word: Word) -> Self {
        Self(word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Set { key: Key, value: Value },
    Get { key: Key },
    Del { keys: Vec<Key> },
}

impl Command {
    /// Turns words such as `set foo bar` into a command. The name is case-insensitive.
    pub fn parse(words: Vec<Word>) -> Result<Self, Error> {
        let mut words = words.into_iter();
        let name_bytes = words.next().unwrap_or_default();
        let name = String::from_utf8_lossy(&name_bytes);
        let arguments: Vec<Word> = words.collect();

        match name.to_ascii_lowercase().as_str() {
            SET => parse_set(arguments),
            GET => parse_get(arguments),
            DEL => parse_del(arguments),
            _ => Err(Error::UnknownCommand(name.into_owned())),
        }
    }

    /// The reverse of `parse`: the command as words, starting with its name.
    pub(crate) fn to_words(&self) -> Vec<Word> {
        let (name, arguments) = match self {
            Self::Set { key, value } => (SET, vec![key.as_bytes(), value.as_bytes()]),
            Self::Get { key } => (GET, vec![key.as_bytes()]),
            Self::Del { keys } => (DEL, keys.iter().map(Key::as_bytes).collect()),
        };

        let mut words = vec![name.as_bytes().to_vec()];
        words.extend(arguments.into_iter().map(<[u8]>::to_vec));
        words
    }
}

fn parse_set(arguments: Vec<Word>) -> Result<Command, Error> {
    let [key, value] = exact_arguments(SET, arguments)?;
    Ok(Command::Set {
        key: key.into(),
        value: value.into(),
    })
}

fn parse_get(arguments: Vec<Word>) -> Result<Command, Error> {
    let [key] = exact_arguments(GET, arguments)?;
    Ok(Command::Get { key: key.into() })
}

fn parse_del(arguments: Vec<Word>) -> Result<Command, Error> {
    if arguments.is_empty() {
        return Err(wrong_argument_count(DEL));
    }
    let keys = arguments.into_iter().map(Key::from).collect();
    Ok(Command::Del { keys })
}

fn exact_arguments<const COUNT: usize>(
    name: &str,
    arguments: Vec<Word>,
) -> Result<[Word; COUNT], Error> {
    arguments.try_into().map_err(|_| wrong_argument_count(name))
}

fn wrong_argument_count(name: &str) -> Error {
    Error::WrongArgumentCount(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Command, Error> {
        let words = text.split_whitespace().map(|word| word.as_bytes().to_vec());
        Command::parse(words.collect())
    }

    fn key(text: &str) -> Key {
        Key(text.as_bytes().to_vec())
    }

    fn value(text: &str) -> Value {
        Value(text.as_bytes().to_vec())
    }

    #[test]
    fn parses_each_command() {
        let set = Command::Set {
            key: key("foo"),
            value: value("bar"),
        };
        let get = Command::Get { key: key("foo") };
        let del = Command::Del {
            keys: vec![key("a"), key("b")],
        };

        assert_eq!(parse("set foo bar"), Ok(set));
        assert_eq!(parse("get foo"), Ok(get));
        assert_eq!(parse("del a b"), Ok(del));
    }

    #[test]
    fn only_the_name_ignores_case() {
        assert_eq!(parse("GeT Foo"), Ok(Command::Get { key: key("Foo") }));
    }

    #[test]
    fn rejects_wrong_argument_counts() {
        for text in ["set", "set foo", "set foo bar EX", "GET", "get a b", "del"] {
            let name = text[..3].to_lowercase();
            assert_eq!(
                parse(text),
                Err(Error::WrongArgumentCount(name)),
                "for {text:?}"
            );
        }
    }

    #[test]
    fn rejects_unknown_and_empty_commands() {
        assert_eq!(
            parse("Foo bar"),
            Err(Error::UnknownCommand("Foo".to_string()))
        );
        assert_eq!(parse(""), Err(Error::UnknownCommand(String::new())));
    }

    #[test]
    fn keeps_bytes_that_are_not_text() {
        let words = vec![b"set".to_vec(), vec![0, 255], vec![13, 10]];
        let command = Command::parse(words.clone()).unwrap();

        assert_eq!(command.to_words(), words);
    }
}
