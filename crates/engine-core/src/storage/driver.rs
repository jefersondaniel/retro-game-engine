//! Host-side scheduling between `Storage` and a `StorageBackend`.
//!
//! Hosts create a `StorageDriver` from `GameConfig::storage_id` and the
//! game's backend, poll the load before constructing the game, call `pump`
//! once per frame, and call `finish_storage_blocking` before exiting where
//! blocking is allowed. The driver's methods are identical on every target;
//! the blocking helpers are separate native-only functions.
//! Policy: at most one write is in flight; pending changes are written as soon
//! as the previous write completes (later `set`s on the same key coalesce
//! meanwhile); a failed write is retried after `RETRY_DELAY` or on `flush`.

use std::task::Poll;
use std::time::Duration;

use super::{Storage, StorageBackend, StorageChange, StorageChanges, StorageFlush, StorageId};

const RETRY_DELAY: Duration = Duration::from_secs(2);

#[doc(hidden)]
pub struct StorageDriver {
    backend: Option<Box<dyn StorageBackend>>,
    loading: bool,
    in_flight: Option<InFlightWrite>,
    retry_in: Duration,
}

/// The write the backend is doing, and the newest `flush` request it covers.
struct InFlightWrite {
    changes: StorageChanges,
    covers: StorageFlush,
}

impl StorageDriver {
    /// Validate the id and begin loading. With an unset id the driver is
    /// inert and `Storage::set` reports that storage is disabled.
    pub fn start(
        id: StorageId,
        mut backend: Box<dyn StorageBackend>,
    ) -> anyhow::Result<(Self, Storage)> {
        let id = id.validate()?;
        let mut storage = Storage {
            id,
            ..Storage::default()
        };
        let mut driver = Self {
            backend: None,
            loading: false,
            in_flight: None,
            retry_in: Duration::ZERO,
        };
        if let Some(id) = id {
            match backend.start_load(id) {
                Ok(()) => driver.loading = true,
                Err(error) => storage.failure = Some(load_failure(&error)),
            }
            driver.backend = Some(backend);
        }
        Ok((driver, storage))
    }

    /// Poll the startup load; returns `true` once the game may be constructed.
    pub fn poll_load(&mut self, storage: &mut Storage) -> bool {
        if !self.loading {
            return true;
        }
        let Some(backend) = self.backend.as_mut() else {
            self.loading = false;
            return true;
        };
        match backend.poll_load() {
            Poll::Pending => false,
            Poll::Ready(result) => {
                self.loading = false;
                match result {
                    Ok(entries) => storage.install_loaded(entries),
                    Err(error) => storage.failure = Some(load_failure(&error)),
                }
                true
            }
        }
    }

    /// Give up on a startup load that is taking too long, for hosts that
    /// cannot block (wasm). The game then runs with empty, unsaved storage and
    /// a failed status; the backend is dropped so nothing saved earlier can be
    /// overwritten by a session that never saw it.
    pub fn abandon_load(&mut self, storage: &mut Storage, reason: &str) {
        if !self.loading {
            return;
        }
        self.loading = false;
        self.backend = None;
        storage.failure = Some(format!("could not load saved data: {reason}"));
    }

    /// Advance writes. Call once per frame after `Game::frame`, with that
    /// frame's `dt` (used only for the retry delay).
    pub fn pump(&mut self, storage: &mut Storage, dt: Duration) {
        if self.loading && !self.poll_load(storage) {
            return;
        }
        let Some(backend) = self.backend.as_mut() else {
            // Nothing can be written: every request so far fails.
            storage.pending.clear();
            storage.flush_requested = false;
            let requested = storage.flushes.covered_now();
            storage.flushes.failed(requested);
            return;
        };

        if let Some(write) = &self.in_flight {
            match backend.poll_write() {
                Poll::Pending => {
                    storage.write_in_flight = true;
                    return;
                }
                Poll::Ready(Ok(())) => {
                    let decided = storage.flushes.decided_by_write(write.covers);
                    storage.flushes.saved(decided);
                    self.in_flight = None;
                    if storage.pending.is_empty() {
                        storage.failure = None;
                    }
                }
                Poll::Ready(Err(error)) => {
                    let InFlightWrite { changes, covers } = self.in_flight.take().expect("polled");
                    requeue(storage, changes);
                    storage.failure = Some(format!("could not save data: {error:#}"));
                    let decided = storage.flushes.decided_by_write(covers);
                    storage.flushes.failed(decided);
                    self.retry_in = RETRY_DELAY;
                }
            }
        }
        storage.write_in_flight = false;
        // Requests made with nothing to write and nothing in flight are done:
        // a change set since goes into a write of its own.
        let written = storage.flushes.already_written();
        storage.flushes.saved(written);

        if self.retry_in > Duration::ZERO && !storage.flush_requested {
            self.retry_in = self.retry_in.saturating_sub(dt);
            return;
        }
        self.retry_in = Duration::ZERO;

        if storage.pending.is_empty() {
            // Nothing waits and nothing is in flight: every change so far is
            // written, or was a no-op.
            storage.flush_requested = false;
            let requested = storage.flushes.covered_now();
            storage.flushes.saved(requested);
            return;
        }
        // Every change still waiting goes into this write, those a failed
        // write gave back too, so it covers every request made so far.
        let covers = storage.flushes.covered_now();
        let changes = StorageChanges::from_pending(std::mem::take(&mut storage.pending));
        match backend.start_write(changes.clone()) {
            Ok(()) => {
                self.in_flight = Some(InFlightWrite { changes, covers });
                storage.write_in_flight = true;
            }
            Err(error) => {
                requeue(storage, changes);
                storage.failure = Some(format!("could not save data: {error:#}"));
                storage.flushes.failed(covers);
                self.retry_in = RETRY_DELAY;
            }
        }
    }
}

/// Wait for the startup load, up to `timeout`. For hosts that construct the
/// game synchronously (native, libretro); wasm polls from its frame loop.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_storage_blocking(
    driver: &mut StorageDriver,
    storage: &mut Storage,
    timeout: Duration,
) -> anyhow::Result<()> {
    let deadline = std::time::Instant::now() + timeout;
    while !driver.poll_load(storage) {
        if std::time::Instant::now() >= deadline {
            anyhow::bail!("loading saved game data took longer than {timeout:?}");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// Write everything pending and wait for it, up to `timeout`. For host
/// shutdown paths where blocking is acceptable (native exit, libretro
/// unload). Returns `false` if data may not have been saved.
#[cfg(not(target_arch = "wasm32"))]
pub fn finish_storage_blocking(
    driver: &mut StorageDriver,
    storage: &mut Storage,
    timeout: Duration,
) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        storage.flush_requested = true;
        driver.pump(storage, Duration::ZERO);
        if driver.in_flight.is_none() && storage.pending.is_empty() {
            return storage.failure.is_none();
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Put failed changes back unless the game set a newer value meanwhile.
fn requeue(storage: &mut Storage, changes: StorageChanges) {
    for change in changes.into_iter_changes() {
        let key = change.key().to_owned();
        if storage.pending.contains_key(&key) {
            continue;
        }
        let value = match change {
            StorageChange::Set { value, .. } => Some(value),
            StorageChange::Remove { .. } => None,
        };
        storage.pending.insert(key, value);
    }
}

fn load_failure(error: &anyhow::Error) -> String {
    format!("could not load saved data: {error:#}")
}
