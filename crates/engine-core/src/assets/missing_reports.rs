//! Which failed loads are worth a warning (ADR 0060).
//!
//! A load is *required* unless the game asked for it with one of the
//! `Assets::load_optional*` methods. Every failure of a required load is
//! logged as a warning, which is how a mistyped path shows up. An *optional*
//! load is one step of a search the game owns: a missing file there is an
//! expected answer that sends the search on to its next place, and the game
//! reports the search's outcome itself. Only `AssetNotFound` is expected;
//! any other failure of an optional load is still a warning.
//!
//! Requests for the same path share one handle, so the bookkeeping is per
//! handle. A required request that joins an optional one still in flight
//! makes it required. A required request that reuses a handle whose quiet
//! miss was never reported reports it then, once. The rest of the request
//! state lives in `request.rs`; the logging itself in `assets.rs`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::generic_assets::GenericHandleKey;
use crate::AssetNotFound;

/// Whether a load's missing file is worth a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MissingFile {
    /// The game needs the file: a missing one is a warning.
    Warn,
    /// The game looks for the file among others and reports the outcome
    /// itself: a missing one is logged at debug level only.
    Expected,
}

/// How a failed load is logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureReport {
    Warning,
    /// An expected miss: debug level, and kept for a later required request.
    Quiet,
}

/// The handles whose reporting differs from the default.
#[derive(Debug, Default)]
pub(super) struct MissingReports {
    /// Handles in flight that only optional requests asked for.
    optional_in_flight: HashSet<GenericHandleKey>,
    /// Handles that failed with `AssetNotFound` quietly, with the error a
    /// later required request reports.
    unreported_misses: HashMap<GenericHandleKey, Arc<anyhow::Error>>,
}

impl MissingReports {
    /// A new request for `key` was sent.
    pub(super) fn requested(&mut self, key: GenericHandleKey, missing: MissingFile) {
        if missing == MissingFile::Expected {
            self.optional_in_flight.insert(key);
        }
    }

    /// Another request reuses `key`. A required one makes an optional load
    /// in flight required, and returns a quiet miss it now has to report.
    pub(super) fn reused(
        &mut self,
        key: GenericHandleKey,
        missing: MissingFile,
    ) -> Option<Arc<anyhow::Error>> {
        if missing == MissingFile::Expected {
            return None;
        }
        self.optional_in_flight.remove(&key);
        self.unreported_misses.remove(&key)
    }

    /// The load of `key` succeeded.
    pub(super) fn succeeded(&mut self, key: GenericHandleKey) {
        self.optional_in_flight.remove(&key);
    }

    /// The load of `key` failed with `error`: how to log it.
    pub(super) fn failed(
        &mut self,
        key: GenericHandleKey,
        error: &Arc<anyhow::Error>,
    ) -> FailureReport {
        let optional = self.optional_in_flight.remove(&key);
        if optional && error.is::<AssetNotFound>() {
            self.unreported_misses.insert(key, error.clone());
            FailureReport::Quiet
        } else {
            FailureReport::Warning
        }
    }

    /// The handle `key` was unloaded.
    pub(super) fn forget(&mut self, key: GenericHandleKey) {
        self.optional_in_flight.remove(&key);
        self.unreported_misses.remove(&key);
    }
}
