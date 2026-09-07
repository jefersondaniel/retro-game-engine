//! Decode-worker diagnostics independent of audio-device transport.
//!
//! Hosts combine these counters with their own callback/underrun reporting.
//! Worker joins are confined to shutdown and the existing retirement worker.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Snapshot of compressed playback decoder failures.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StreamDiagnostics {
    /// Terminal streamed decode failures observed by background workers.
    pub stream_errors: u64,
}

/// Cheap, cloneable observer that does not own a decoder worker or device.
#[derive(Clone, Default)]
pub struct StreamDiagnosticsReader {
    errors: Arc<AtomicU64>,
}

impl StreamDiagnosticsReader {
    /// Observe the current cumulative count.
    pub fn snapshot(&self) -> StreamDiagnostics {
        StreamDiagnostics {
            stream_errors: self.errors.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct StreamDiagnosticsRecorder {
    reader: StreamDiagnosticsReader,
}

impl StreamDiagnosticsRecorder {
    pub(crate) fn reader(&self) -> StreamDiagnosticsReader {
        self.reader.clone()
    }

    pub(crate) fn record_stream_error(&self, error: impl std::fmt::Display) {
        self.reader.errors.fetch_add(1, Ordering::Relaxed);
        eprintln!("software audio stream error: {error}");
    }
}

pub(crate) fn join_worker_with_warning(worker: JoinHandle<()>) {
    let name = worker
        .thread()
        .name()
        .unwrap_or("unnamed audio worker")
        .to_owned();
    if let Err(panic) = worker.join() {
        let message = panic
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("non-string panic payload");
        eprintln!("audio worker {name:?} panicked during shutdown: {message}");
    }
}
