//! Shared winit/glutin app runtime for the native desktop and Android hosts.
//!
//! Desktop enters through `run`, Android through `run_android` (called by the
//! `android_main` that `engine::run!` generates). Both drive the same
//! `runtime` frame loop; `android` holds the Android-only services. Tests and
//! the optional desktop smoke feature drive the same core through private
//! harnesses without adding host-specific behavior to game examples.

#[cfg(target_os = "android")]
mod android;
mod audio;
mod diagnostics;
mod event_loop;
mod gl;
mod input;
mod loader;
mod runtime;
mod storage;

#[cfg(all(feature = "smoke", not(target_os = "android")))]
pub(crate) mod smoke;

#[cfg(target_os = "android")]
pub use android::run_android;

#[cfg(not(target_os = "android"))]
pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    runtime::run::<G>()
}
