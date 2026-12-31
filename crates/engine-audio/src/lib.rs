//! Software mixing and bounded compressed-audio decoding for std hosts.
//!
//! Hosts supply their own output transport. The backend is driven on the game
//! thread, and mixes there or on a [`SoundThread`]. Compressed sound is decoded
//! on threads of its own. This crate has no window, graphics, or audio-device
//! dependencies.

mod audio;
mod diagnostics;
pub use audio::{Cushion, SoftwareAudioBackend, SoftwareMixer, SoundThread, UnheardMix};
pub use diagnostics::{StreamDiagnostics, StreamDiagnosticsReader};

#[cfg(test)]
mod allocation_counter;
#[cfg(test)]
mod build_script_tests;
#[cfg(test)]
#[global_allocator]
static ALLOCATOR: allocation_counter::CountingAllocator = allocation_counter::CountingAllocator;
