//! Shared winit app runtime for the native desktop, Android, and iOS hosts.
//!
//! Desktop and iOS enter through `run` (from the game's `main`), Android
//! through `run_android` (called by the `android_main` that `engine::run!`
//! generates). All drive the same
//! `runtime` frame loop; `android` holds the Android-only services. Tests and
//! the optional desktop smoke feature drive the same core through private
//! harnesses without adding host-specific behavior to game examples.

#[cfg(target_os = "android")]
mod android;
mod audio;
mod diagnostics;
mod event_loop;
mod frame_pacing;
#[cfg(feature = "frame-stages")]
mod frame_stages;
mod gl;
mod graphics;
mod input;
mod keep_screen_on;
mod loader;
mod logging;
mod runtime;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod soft;
mod storage;
mod window_init;

#[cfg(all(feature = "smoke", not(any(target_os = "android", target_os = "ios"))))]
pub(crate) mod smoke;

#[cfg(target_os = "android")]
pub use android::run_android;

#[cfg(not(target_os = "android"))]
pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    runtime::run::<G>()
}
