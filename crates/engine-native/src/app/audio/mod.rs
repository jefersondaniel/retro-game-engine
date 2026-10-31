//! Native device transport for host-shared software audio.
//!
//! Mixing and decode live in engine-audio; this module owns the callback ring
//! and the device stream (cpal, or OpenSL ES on Android). The native runtime
//! pushes each filled buffer explicitly.

#[cfg(not(target_os = "android"))]
mod device_cpal;
#[cfg(target_os = "android")]
mod device_opensles;
mod output;
pub(super) use output::{NativeAudioDiagnostics, NativeAudioDiagnosticsReader, NativeAudioOutput};

#[cfg(test)]
mod tests;
