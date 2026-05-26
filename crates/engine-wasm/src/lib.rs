//! Browser host-runner public seam for wasm builds.
//!
//! This crate exposes only the wasm entry macro, `run`, logging, and the hidden
//! wasm-bindgen re-export used by `engine::run!`. Browser subsystems live in
//! private modules so WebAudio, WebGL, DOM, input, and loading details do not
//! become game-facing API.

use engine_core::Game;

mod audio;
mod browser;
mod input;
mod loader;
mod runtime;
mod webgl;

pub use wasm_bindgen as __wasm_bindgen;

#[macro_export]
macro_rules! export_start {
    ($game:ty) => {
        #[allow(unused_imports)]
        use $crate::__wasm_bindgen as wasm_bindgen;

        #[wasm_bindgen::prelude::wasm_bindgen(start)]
        pub fn __engine_start() {
            if let Err(error) = $crate::run::<$game>() {
                $crate::log_error(&format!("engine wasm startup failed: {error:#}"));
                panic!("engine wasm startup failed: {error:#}");
            }
        }
    };
}

pub fn run<G: Game>() -> anyhow::Result<()> {
    runtime::run::<G>()
}

pub fn log_error(message: &str) {
    web_sys::console::error_1(&message.into());
}
