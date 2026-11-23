//! Software mixing and bounded compressed-audio decoding for std hosts.
//!
//! Native and libretro hosts supply their own output transport. The backend
//! is driven on the game thread and uses OS threads only for compressed decode.
//! This crate has no window, graphics, or audio-device dependencies.

mod audio;
mod diagnostics;
pub use audio::SoftwareAudioBackend;
pub use diagnostics::{StreamDiagnostics, StreamDiagnosticsReader};

#[cfg(test)]
mod allocation_counter;
#[cfg(test)]
mod build_script_tests;
#[cfg(test)]
#[global_allocator]
static ALLOCATOR: allocation_counter::CountingAllocator = allocation_counter::CountingAllocator;
