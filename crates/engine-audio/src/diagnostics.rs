//! Decode-worker diagnostics independent of audio-device transport.
//!
//! Hosts combine these counters with their own callback/underrun reporting.
//! Worker joins are confined to shutdown and the existing retirement worker.
//! [`catch_decoder_panic`] turns a panic inside a decoder into that one
//! sound's error, so that a hostile file cannot stop a worker.

use std::panic::{catch_unwind, AssertUnwindSafe};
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
        let message = panic_message(panic.as_ref());
        eprintln!("audio worker {name:?} panicked during shutdown: {message}");
    }
}

/// Runs one decode and returns a panic inside it as an error.
///
/// Decoders parse untrusted bytes, and a defect they hit (an index out of
/// range, an overflow) panics. The worker that ran the decode reports the
/// sound as failed and carries on. A decoder holds no state shared with
/// the worker beyond what `decode` borrows, and every caller drops that
/// state after an error, so observing it after a panic is not possible.
/// Builds with `panic = "abort"` end the process instead; no host profile
/// in this repository uses it.
pub(crate) fn catch_decoder_panic<T>(
    decode: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    catch_unwind(AssertUnwindSafe(decode)).unwrap_or_else(|panic| {
        Err(anyhow::anyhow!(
            "audio decoder panicked: {}",
            panic_message(panic.as_ref())
        ))
    })
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload")
}
