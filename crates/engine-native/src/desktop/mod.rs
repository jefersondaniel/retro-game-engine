//! Desktop implementation of the native host runner.
//!
//! This module owns the supported desktop path. Public `run` delegates into the
//! winit/glutin runtime; tests and the optional smoke feature can drive the same
//! core through private harnesses without adding host-specific behavior to game
//! examples.

mod audio;
mod diagnostics;
mod event_loop;
mod gl;
mod input;
mod loader;
mod runtime;
mod storage;

#[cfg(feature = "smoke")]
pub(crate) mod smoke;

pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    runtime::run::<G>()
}
