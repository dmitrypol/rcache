//! Runs commands against the store.

use common::commands::{Command, Key};
use common::protocol::Reply;

use crate::store::Store;

pub(crate) fn execute(command: Command, store: &Store) -> Reply {
    match command {
        Command::Set { key, value } => {
            store.set(key, value);
            Reply::Ok
        }
        Command::Get { key } => store.get(&key).map_or(Reply::Nil, Reply::Value),
        Command::Del { keys } => Reply::Integer(delete_all(&keys, store)),
    }
}

/// Returns how many of the keys existed.
fn delete_all(keys: &[Key], store: &Store) -> i64 {
    keys.iter().map(|key| i64::from(store.delete(key))).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, store: &Store) -> Reply {
        let words = text.split_whitespace().map(|word| word.as_bytes().to_vec());
        let command = Command::parse(words.collect()).unwrap();
        execute(command, store)
    }

    fn value(text: &str) -> Reply {
        Reply::Value(text.as_bytes().to_vec().into())
    }

    #[test]
    fn set_stores_and_replaces_a_value() {
        let store = Store::default();

        assert_eq!(run("set foo bar", &store), Reply::Ok);
        assert_eq!(run("get foo", &store), value("bar"));
        assert_eq!(run("set foo other", &store), Reply::Ok);
        assert_eq!(run("get foo", &store), value("other"));
    }

    #[test]
    fn get_missing_key_is_nil() {
        assert_eq!(run("get foo", &Store::default()), Reply::Nil);
    }

    #[test]
    fn del_counts_only_removed_keys() {
        let store = Store::default();
        run("set a 1", &store);
        run("set b 2", &store);

        assert_eq!(run("del a missing b a", &store), Reply::Integer(2));
        assert_eq!(run("get a", &store), Reply::Nil);
        assert_eq!(run("del a", &store), Reply::Integer(0));
    }
}
