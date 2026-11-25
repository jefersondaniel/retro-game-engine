//! Native app host runner for the portable `Game` contract: desktop
//! (Windows/macOS/Linux), Android, and iOS (ADR 0027).
//!
//! All three share one winit/glow/cpal runtime in `app`. Platform differences
//! (Android activity entry, APK and app-bundle asset reads, app-private
//! storage, logcat, GLES and EAGL contexts, surface loss on pause) stay behind
//! `cfg`s inside that module. Window handles, GL contexts, and audio streams
//! never leave this crate. wasm keeps compiling this crate as an honest
//! unsupported seam so workspace cross-target checks do not pull windowing
//! dependencies in.

#[cfg(test)]
mod allocation_counter;

#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: allocation_counter::CountingAllocator =
    allocation_counter::CountingAllocator;

#[cfg(not(target_arch = "wasm32"))]
mod app;

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub use app::run;

#[cfg(target_os = "android")]
pub use app::run_android;

/// Re-exported so `engine::run!` can name the activity type in the
/// `android_main` it generates without game crates depending on winit.
#[cfg(target_os = "android")]
#[doc(hidden)]
pub use winit::platform::android::activity::AndroidApp;

#[cfg(target_arch = "wasm32")]
pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    let _ = G::config();
    anyhow::bail!("engine-native host runner is only available on desktop, Android, and iOS")
}

#[cfg(all(
    feature = "smoke",
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
#[doc(hidden)]
pub mod smoke {
    //! Private native smoke helpers used by automated verification.
    //!
    //! This module is intentionally feature-gated and not re-exported by
    //! `engine`; normal games use only `engine::run!(Game)`.

    pub use crate::app::smoke::{
        draws_on_the_cpu, run_audio_probe, run_capture, run_capture_when, write_capture_ppm,
        AudioSmokeDiagnostics, AudioSmokeOptions, AudioSmokeOutcome, AudioSmokeReport,
        AudioSmokeRoutes, Capture, CaptureStats, PixelSummary, SmokeOptions,
    };
}
