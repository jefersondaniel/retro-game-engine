//! Native device transport for host-shared software audio.
//!
//! Mixing and decode live in engine-audio; this module owns cpal and the
//! callback ring. The native runtime pushes each filled buffer explicitly.

mod output;
pub(super) use output::{NativeAudioDiagnostics, NativeAudioDiagnosticsReader, NativeAudioOutput};

#[cfg(test)]
mod tests;
