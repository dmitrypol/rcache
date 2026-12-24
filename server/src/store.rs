//! The data held by the server.

use common::commands::{Key, Value};
use dashmap::DashMap;

/// Shared by all connections, which may run on different threads.
/// No method returns a reference into the map, so no lock outlives a call.
#[derive(Debug, Default)]
pub(crate) struct Store {
    entries: DashMap<Key, Value>,
}

impl Store {
    pub(crate) fn set(&self, key: Key, value: Value) {
        self.entries.insert(key, value);
    }

    pub(crate) fn get(&self, key: &Key) -> Option<Value> {
        let entry = self.entries.get(key)?;
        Some(entry.value().clone())
    }

    /// Returns whether the key existed.
    pub(crate) fn delete(&self, key: &Key) -> bool {
        self.entries.remove(key).is_some()
    }
}
