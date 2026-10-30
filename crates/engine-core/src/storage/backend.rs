//! The pluggable storage backend seam and the in-memory backend.
//!
//! A `StorageBackend` only moves bytes between the engine and a place that
//! keeps them. It must never block a frame: `start_*` begins work and returns
//! quickly, and the host calls `poll_*` once per frame until it is `Ready`.
//! Backends that finish synchronously simply return `Ready` on the first poll.
//! This shape works on every host without an async runtime, including browser
//! APIs that complete through callbacks.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::task::Poll;

/// Where a game's saved data lives. Return one from `Game::storage()` to
/// replace the host default (files on desktop, Android, iOS, and libretro, IndexedDB
/// on web).
///
/// Backends live on the game thread. Implementations that do slow work (disk,
/// network) must hand it to a background thread or an async browser API.
pub trait StorageBackend {
    /// Begin reading everything saved for `id`, a validated `StorageId`.
    fn start_load(&mut self, id: &str) -> anyhow::Result<()>;

    /// Polled until `Ready`; the game is constructed after that. A load error
    /// leaves the game running with empty storage and a failed status.
    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>>;

    /// Begin persisting `changes`, in order. At most one write is in flight.
    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()>;

    /// Polled until `Ready`. On error the engine keeps the changes and retries.
    fn poll_write(&mut self) -> Poll<anyhow::Result<()>>;
}

/// Key-value pairs read by a backend at startup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredEntries {
    entries: Vec<(String, Vec<u8>)>,
}

impl StoredEntries {
    /// An empty set, for a backend with nothing saved yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one saved entry. Entries with invalid keys or oversized values are
    /// skipped at install time and reported through `Storage::status`.
    pub fn push(&mut self, key: impl Into<String>, value: impl Into<Vec<u8>>) {
        self.entries.push((key.into(), value.into()));
    }

    /// Number of entries read.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing was read.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entries in the order they were pushed.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_slice()))
    }

    pub(super) fn into_inner(self) -> Vec<(String, Vec<u8>)> {
        self.entries
    }
}

/// One change to persist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageChange {
    /// Save `value` under `key`, replacing any earlier value.
    Set { key: String, value: Arc<[u8]> },
    /// Delete `key`; deleting a missing key must succeed.
    Remove { key: String },
}

impl StorageChange {
    /// The key this change applies to.
    pub fn key(&self) -> &str {
        match self {
            Self::Set { key, .. } | Self::Remove { key } => key,
        }
    }
}

/// The changes a backend should persist in one write, at most one per key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StorageChanges {
    changes: Vec<StorageChange>,
}

impl StorageChanges {
    /// Changes in key order.
    pub fn iter(&self) -> impl Iterator<Item = &StorageChange> {
        self.changes.iter()
    }

    /// Number of changes in this write.
    pub fn len(&self) -> usize {
        self.changes.len()
    }

    /// Whether this write has no changes.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    pub(super) fn from_pending(pending: BTreeMap<String, Option<Arc<[u8]>>>) -> Self {
        Self {
            changes: pending
                .into_iter()
                .map(|(key, value)| match value {
                    Some(value) => StorageChange::Set { key, value },
                    None => StorageChange::Remove { key },
                })
                .collect(),
        }
    }

    pub(super) fn into_iter_changes(self) -> impl Iterator<Item = StorageChange> {
        self.changes.into_iter()
    }
}

impl<'a> IntoIterator for &'a StorageChanges {
    type Item = &'a StorageChange;
    type IntoIter = std::slice::Iter<'a, StorageChange>;

    fn into_iter(self) -> Self::IntoIter {
        self.changes.iter()
    }
}

/// Keeps data only while the game runs. Useful for tests, demos, and games
/// that must not write anything to the player's machine.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    saved: BTreeMap<String, Vec<u8>>,
}

impl MemoryStorage {
    /// Start with nothing saved.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start with these entries already "saved", for tests.
    pub fn with_entries(entries: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        Self {
            saved: entries.into_iter().collect(),
        }
    }
}

impl StorageBackend for MemoryStorage {
    fn start_load(&mut self, _id: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        let mut entries = StoredEntries::new();
        for (key, value) in &self.saved {
            entries.push(key.clone(), value.clone());
        }
        Poll::Ready(Ok(entries))
    }

    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()> {
        for change in changes.into_iter_changes() {
            match change {
                StorageChange::Set { key, value } => {
                    self.saved.insert(key, value.to_vec());
                }
                StorageChange::Remove { key } => {
                    self.saved.remove(&key);
                }
            }
        }
        Ok(())
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
