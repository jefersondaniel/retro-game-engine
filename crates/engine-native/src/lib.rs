//! Native desktop host runner for the portable `Game` contract.
//!
//! Desktop windowing, OpenGL context handles, filesystem loading, input events,
//! and smoke capture stay inside this crate. Non-desktop targets keep compiling
//! this crate as an honest unsupported seam so workspace cross-target checks do
//! not pull desktop windowing dependencies into web or unsupported standalone Android/iOS builds.

#[cfg(test)]
mod allocation_counter;

#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: allocation_counter::CountingAllocator =
    allocation_counter::CountingAllocator;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
mod desktop;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub use desktop::run;

#[cfg(not(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
)))]
pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    let _ = G::config();
    anyhow::bail!("engine-native host runner is only available on desktop targets")
}

#[cfg(all(
    feature = "smoke",
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
#[doc(hidden)]
pub mod smoke {
    //! Private native smoke helpers used by automated verification.
    //!
    //! This module is intentionally feature-gated and not re-exported by
    //! `engine`; normal games use only `engine::run!(Game)`.

    pub use crate::desktop::smoke::{
        run_audio_probe, run_capture, run_capture_when, write_capture_ppm, AudioSmokeDiagnostics,
        AudioSmokeOptions, AudioSmokeOutcome, AudioSmokeReport, AudioSmokeRoutes, Capture,
        CaptureStats, PixelSummary, SmokeOptions,
    };
}
