//! Persistent game storage: the `ctx.storage` key-value store (ADR 0021).
//!
//! Games read and write an in-memory copy, so `get`/`set` never block a frame.
//! The host loads saved data through a `StorageBackend` before `Game::new` and
//! writes changes back in the background through `StorageDriver`
//! (`driver.rs`). Backends only move bytes; validation, limits, and write
//! coalescing live here so every backend behaves the same.
//!
//! - `backend.rs`: the pluggable `StorageBackend` trait and `MemoryStorage`.
//! - `file.rs`: `FileStorage`, one file per key (native desktop, Android, and
//!   libretro).
//! - `flush.rs`: what each `flush` request has come to, for `flush_status`.
//! - Host-specific defaults (data directories, IndexedDB) live in host crates.

use std::collections::BTreeMap;
use std::sync::Arc;

mod backend;
mod driver;
#[cfg(not(target_arch = "wasm32"))]
mod file;
mod flush;

#[cfg(test)]
mod tests;

pub use backend::{MemoryStorage, StorageBackend, StorageChange, StorageChanges, StoredEntries};
pub use driver::StorageDriver;
#[cfg(not(target_arch = "wasm32"))]
pub use driver::{finish_storage_blocking, load_storage_blocking};
#[cfg(not(target_arch = "wasm32"))]
pub use file::FileStorage;
pub use flush::{StorageFlush, StorageFlushStatus};

/// Longest allowed key, in bytes.
pub const MAX_STORAGE_KEY_LEN: usize = 64;
/// Largest allowed value, in bytes.
pub const MAX_STORAGE_VALUE_BYTES: usize = 1024 * 1024;
/// Largest total of all values for one game, in bytes.
pub const MAX_STORAGE_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const MAX_STORAGE_ID_LEN: usize = 128;

/// Stable identity that keeps one game's saved data apart from others, set in
/// `GameConfig::storage_id`. Choose it once and never change it; a new id
/// starts with empty storage. The default is unset, which disables storage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct StorageId(Option<&'static str>);

impl StorageId {
    /// `id` uses letters, digits, `.`, `-`, and `_`, starts with a letter or
    /// digit, and is at most 128 bytes, for example `"com.example.space-dodge"`.
    /// It is validated when the game starts.
    pub const fn new(id: &'static str) -> Self {
        Self(Some(id))
    }

    /// No id: storage is disabled and `Storage::set` returns
    /// `StorageError::Disabled`. This is the `GameConfig` default.
    pub const fn unset() -> Self {
        Self(None)
    }

    /// The id text, or `None` when unset.
    pub const fn as_str(self) -> Option<&'static str> {
        self.0
    }

    pub(crate) fn validate(self) -> Result<Option<&'static str>, StorageError> {
        let Some(id) = self.0 else {
            return Ok(None);
        };
        if id.is_empty() || id.len() > MAX_STORAGE_ID_LEN || !is_storage_name(id) {
            return Err(StorageError::InvalidId { id: id.to_owned() });
        }
        Ok(Some(id))
    }
}

/// Whether everything set so far has been written by the backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageStatus {
    /// All changes are persisted (or there were none).
    Saved,
    /// Changes are waiting to be written or being written.
    Saving,
    /// The last load or write failed. Data stays in memory and writes are
    /// retried; the status returns to `Saved` after a successful write.
    Failed(String),
}

/// Why a storage call or startup was rejected. Rejected calls change nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    /// `GameConfig::storage_id` is unset.
    #[error("storage is disabled: set GameConfig::storage_id to save data")]
    Disabled,
    #[error("invalid storage id {id:?}: use 1-128 letters, digits, '.', '-', or '_', starting with a letter or digit and not a reserved device name such as \"con\"")]
    /// `GameConfig::storage_id` breaks the naming rules; the game fails to start.
    InvalidId { id: String },
    #[error("invalid storage key {key:?}: use 1-64 letters, digits, '.', '-', or '_', starting with a letter or digit and not a reserved device name such as \"con\"")]
    /// The key breaks the naming rules or is longer than `MAX_STORAGE_KEY_LEN`.
    InvalidKey { key: String },
    #[error(
        "value for storage key {key:?} is {len} bytes; the limit is {MAX_STORAGE_VALUE_BYTES}"
    )]
    /// The value is larger than `MAX_STORAGE_VALUE_BYTES`.
    ValueTooLarge { key: String, len: usize },
    #[error("storing key {key:?} would use {total} bytes in total; the limit is {MAX_STORAGE_TOTAL_BYTES}")]
    /// Storing the value would exceed `MAX_STORAGE_TOTAL_BYTES`.
    StorageFull { key: String, total: usize },
}

/// Saved game data for one game, available as `ctx.storage`.
///
/// Reads and writes use memory and return immediately. The host writes
/// changes in the background. Normal shutdown can attempt a final write,
/// which may fail or time out. `flush` requests an early write. Use
/// `flush_status` to check that request and `status` for the whole store.
#[derive(Debug, Default)]
pub struct Storage {
    id: Option<&'static str>,
    entries: BTreeMap<String, Arc<[u8]>>,
    total_bytes: usize,
    /// Latest unsaved change per key; `None` means removed.
    pending: BTreeMap<String, Option<Arc<[u8]>>>,
    write_in_flight: bool,
    flush_requested: bool,
    failure: Option<String>,
    /// How far the `flush` requests have come (`flush.rs`).
    flushes: flush::FlushProgress,
}

impl Storage {
    /// The saved bytes for `key`, including values set this session.
    pub fn get(&self, key: &str) -> Option<&[u8]> {
        self.entries.get(key).map(|value| &**value)
    }

    /// Whether `key` has a value.
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Saved keys in sorted order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Store `value` under `key`. Fails if storage is disabled, the key is
    /// invalid, or a size limit would be exceeded; nothing changes then.
    /// Setting the same bytes again is a no-op and schedules no write.
    pub fn set(&mut self, key: &str, value: impl Into<Vec<u8>>) -> Result<(), StorageError> {
        self.ensure_enabled()?;
        validate_key(key)?;
        let value = value.into();
        if value.len() > MAX_STORAGE_VALUE_BYTES {
            return Err(StorageError::ValueTooLarge {
                key: key.to_owned(),
                len: value.len(),
            });
        }
        let previous = self.entries.get(key);
        if previous.is_some_and(|previous| **previous == value[..]) {
            return Ok(());
        }
        let total = self.total_bytes - previous.map_or(0, |previous| previous.len()) + value.len();
        if total > MAX_STORAGE_TOTAL_BYTES {
            return Err(StorageError::StorageFull {
                key: key.to_owned(),
                total,
            });
        }
        let value: Arc<[u8]> = value.into();
        self.total_bytes = total;
        self.entries.insert(key.to_owned(), Arc::clone(&value));
        self.pending.insert(key.to_owned(), Some(value));
        Ok(())
    }

    /// Delete `key`. Removing a missing key is a no-op.
    pub fn remove(&mut self, key: &str) -> Result<(), StorageError> {
        self.ensure_enabled()?;
        validate_key(key)?;
        if let Some(previous) = self.entries.remove(key) {
            self.total_bytes -= previous.len();
            self.pending.insert(key.to_owned(), None);
        }
        Ok(())
    }

    /// Ask the host to write pending changes now, skipping any retry delay
    /// after a failure. The returned request tells `flush_status` when
    /// everything set before it is saved, or that writing it failed; keep it
    /// only to report that outcome, for example as a "Saved" message.
    pub fn flush(&mut self) -> StorageFlush {
        self.flush_requested = true;
        self.flushes
            .request(self.pending.is_empty(), !self.write_in_flight)
    }

    /// Whether everything set before `flush` was requested is saved, still
    /// saving, or failed to save. Later changes don't hold it back. A failed
    /// write is retried, and the request turns `Saved` once a retry succeeds.
    ///
    /// Unlike `status`, a failure from before the request doesn't count: the
    /// request is `Failed` only once a write holding its changes failed, or
    /// when nothing can be written at all (storage disabled, or saved data
    /// that never loaded). It doesn't allocate, so it can be asked every
    /// frame; `status` gives the reason for a failure.
    pub fn flush_status(&self, flush: StorageFlush) -> StorageFlushStatus {
        if !self.is_enabled() {
            return StorageFlushStatus::Failed;
        }
        self.flushes.status(flush)
    }

    /// Whether changes are saved, still saving, or failed to save.
    pub fn status(&self) -> StorageStatus {
        if let Some(failure) = &self.failure {
            StorageStatus::Failed(failure.clone())
        } else if self.write_in_flight || !self.pending.is_empty() {
            StorageStatus::Saving
        } else {
            StorageStatus::Saved
        }
    }

    /// Whether `GameConfig::storage_id` is set, so data can be saved.
    pub fn is_enabled(&self) -> bool {
        self.id.is_some()
    }

    fn ensure_enabled(&self) -> Result<(), StorageError> {
        if self.id.is_some() {
            Ok(())
        } else {
            Err(StorageError::Disabled)
        }
    }

    /// Install entries read by a backend at startup. Entries a backend could
    /// not have written through `set` (bad keys, oversized values) are skipped
    /// and reported as a failure, never deleted.
    fn install_loaded(&mut self, loaded: StoredEntries) {
        let mut skipped = 0usize;
        for (key, value) in loaded.into_inner() {
            let total = self.total_bytes + value.len();
            if validate_key(&key).is_err()
                || value.len() > MAX_STORAGE_VALUE_BYTES
                || total > MAX_STORAGE_TOTAL_BYTES
            {
                skipped += 1;
                continue;
            }
            self.total_bytes = total;
            self.entries.insert(key, value.into());
        }
        if skipped > 0 {
            self.failure = Some(format!(
                "ignored {skipped} saved entries with invalid keys or over the size limits"
            ));
        }
    }
}

pub(crate) fn validate_key(key: &str) -> Result<(), StorageError> {
    if key.is_empty() || key.len() > MAX_STORAGE_KEY_LEN || !is_storage_name(key) {
        return Err(StorageError::InvalidKey {
            key: key.to_owned(),
        });
    }
    Ok(())
}

/// Shared by keys and ids. Restricting both to this set lets file backends use
/// them directly as file and directory names on every OS, so the same names
/// are accepted on every host.
fn is_storage_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        && !is_windows_device_name(name)
}

/// Windows reserves these names, even with an extension (`nul.bin`).
fn is_windows_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}
