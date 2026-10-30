//! Native desktop storage setup (ADR 0021).
//!
//! The default backend is `FileStorage` in the OS per-user data directory:
//! `$XDG_DATA_HOME` or `~/.local/share` on Linux and other Unix systems,
//! `~/Library/Application Support` on macOS and inside the app sandbox on iOS,
//! `%APPDATA%` on Windows, and the app's private internal data directory on
//! Android. Games
//! can replace it through `Game::storage()`. The startup load completes before
//! `Game::new`; writes then run in the background and finish on exit.

use std::path::PathBuf;
use std::task::Poll;
use std::time::Duration;

use engine_core::host::{load_storage_blocking, StorageDriver};
use engine_core::{
    FileStorage, Game, GameConfig, Storage, StorageBackend, StorageChanges, StoredEntries,
};

const LOAD_TIMEOUT: Duration = Duration::from_secs(10);
/// How long exit waits for pending writes before giving up.
pub(super) const EXIT_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn start_storage<G: Game>(
    config: &GameConfig,
) -> anyhow::Result<(StorageDriver, Storage)> {
    let backend = G::storage().unwrap_or_else(default_backend);
    let (mut driver, mut storage) = StorageDriver::start(config.storage_id, backend)?;
    load_storage_blocking(&mut driver, &mut storage, LOAD_TIMEOUT)?;
    Ok((driver, storage))
}

fn default_backend() -> Box<dyn StorageBackend> {
    match user_data_root() {
        Some(root) => Box::new(FileStorage::new(root)),
        None => Box::new(UnavailableStorage),
    }
}

#[cfg(target_os = "android")]
fn user_data_root() -> Option<PathBuf> {
    super::android::user_data_root()
}

#[cfg(not(target_os = "android"))]
fn user_data_root() -> Option<PathBuf> {
    let absolute = |value: std::ffi::OsString| {
        let path = PathBuf::from(value);
        path.is_absolute().then_some(path)
    };
    if cfg!(target_os = "windows") {
        return std::env::var_os("APPDATA").and_then(absolute);
    }
    let home = std::env::var_os("HOME").and_then(absolute);
    // On iOS, HOME is the app's sandbox container.
    if cfg!(target_vendor = "apple") {
        return home.map(|home| home.join("Library/Application Support"));
    }
    std::env::var_os("XDG_DATA_HOME")
        .and_then(absolute)
        .or_else(|| home.map(|home| home.join(".local/share")))
}

/// Used when no user data directory can be found: the game still runs, and
/// `ctx.storage.status()` explains why nothing is saved.
struct UnavailableStorage;

const UNAVAILABLE: &str =
    "no user data directory found (HOME, XDG_DATA_HOME, or APPDATA is unset or relative, \
     or Android reported no internal data path)";

impl StorageBackend for UnavailableStorage {
    fn start_load(&mut self, _id: &str) -> anyhow::Result<()> {
        anyhow::bail!(UNAVAILABLE)
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        Poll::Ready(Err(anyhow::anyhow!(UNAVAILABLE)))
    }

    fn start_write(&mut self, _changes: StorageChanges) -> anyhow::Result<()> {
        anyhow::bail!(UNAVAILABLE)
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        Poll::Ready(Err(anyhow::anyhow!(UNAVAILABLE)))
    }
}
