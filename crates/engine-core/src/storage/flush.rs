//! What one `Storage::flush` request has come to, for games that report it
//! (a "Saved" message after a settings screen, a checkpoint notice).
//!
//! `Storage::status` describes the store as a whole: one failure from before
//! a request (a skipped entry at load, a write that a retry has not yet
//! replaced) keeps it `Failed`, so it can't say whether this request's
//! changes were written. Requests are numbered in order instead, and the
//! driver (`driver.rs`) records the newest request each write covered:
//!
//! - a write covers every request made before the driver handed it to the
//!   backend, because it holds every change still waiting then, including
//!   the ones a failed write gave back;
//! - a request made while nothing waits needs only the write in flight then,
//!   so that write decides it too; with no write in flight either, its
//!   changes are already written, so the next pump saves it before any later
//!   change is handed over. A later change can't hold either back;
//! - when it succeeds, those requests are saved;
//! - when it fails, those requests are failed until a later write covering
//!   them succeeds;
//! - with nothing waiting and nothing in flight, every request so far is
//!   saved: its changes were written, or were no-ops (`set` with the same
//!   bytes);
//! - with no backend (the load was abandoned) nothing is ever written, so
//!   every request fails.
//!
//! IndexedDB reports each transaction's `complete` or `error` the same way,
//! one outcome per request rather than one for the whole database. Counting
//! with `u64` can't wrap in practice. The outcome carries no reason, so a
//! game can ask every frame without allocating; `Storage::status` has it.

/// One `Storage::flush` request, to pass to `Storage::flush_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StorageFlush(u64);

/// What one `flush` request has come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageFlushStatus {
    /// Its changes are waiting to be written or being written.
    Saving,
    /// Everything set before the request is persisted.
    Saved,
    /// A write holding its changes failed, or nothing can be written. The
    /// data stays in memory and writes are retried; it turns `Saved` once a
    /// retry succeeds. `Storage::status` gives the reason.
    Failed,
}

/// Requests made, and how far writes have come through them.
#[derive(Debug, Default)]
pub(super) struct FlushProgress {
    /// The newest request made; requests are numbered from 1.
    requested: u64,
    /// Every request up to this one is saved.
    saved_through: u64,
    /// Every request up to this one is in a write that failed. Only those
    /// past `saved_through` are still failed.
    failed_through: u64,
    /// The newest request made while no change waited to be handed to the
    /// backend: it needs nothing past the write in flight then.
    nothing_waiting_through: u64,
    /// The newest request made while nothing waited and nothing was in
    /// flight: everything set before it was already written.
    already_written_through: u64,
}

impl FlushProgress {
    /// A new request; `nothing_waiting` when no change waits to be handed to
    /// the backend, `nothing_in_flight` when no write is being done.
    pub(super) fn request(
        &mut self,
        nothing_waiting: bool,
        nothing_in_flight: bool,
    ) -> StorageFlush {
        self.requested += 1;
        if nothing_waiting {
            self.nothing_waiting_through = self.requested;
            if nothing_in_flight {
                self.already_written_through = self.requested;
            }
        }
        StorageFlush(self.requested)
    }

    /// The requests whose changes were already written when they were made.
    pub(super) fn already_written(&self) -> StorageFlush {
        StorageFlush(self.already_written_through)
    }

    /// The requests a write handed to the backend now covers.
    pub(super) fn covered_now(&self) -> StorageFlush {
        StorageFlush(self.requested)
    }

    /// The requests the write in flight decides, given the newest request
    /// that was waiting when it was handed to the backend: those, and those
    /// made since with nothing waiting.
    pub(super) fn decided_by_write(&self, covers: StorageFlush) -> StorageFlush {
        StorageFlush(covers.0.max(self.nothing_waiting_through))
    }

    pub(super) fn saved(&mut self, through: StorageFlush) {
        self.saved_through = self.saved_through.max(through.0);
    }

    pub(super) fn failed(&mut self, through: StorageFlush) {
        self.failed_through = self.failed_through.max(through.0);
    }

    pub(super) fn status(&self, flush: StorageFlush) -> StorageFlushStatus {
        if flush.0 <= self.saved_through {
            StorageFlushStatus::Saved
        } else if flush.0 <= self.failed_through {
            StorageFlushStatus::Failed
        } else {
            StorageFlushStatus::Saving
        }
    }
}
