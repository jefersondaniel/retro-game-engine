//! Browser host-runner public seam for wasm builds.
//!
//! This crate exposes only the wasm entry macro, `run`, the hidden Web Worker
//! entry point, and the hidden wasm-bindgen re-export used by
//! `engine::run!`. Browser subsystems live in
//! private modules so WebAudio, WebGL, DOM, input, and loading details do not
//! become game-facing API.

use engine_core::Game;

#[cfg(test)]
mod allocation_counter;
mod audio;
mod browser;
mod diagnostics;
mod heap;
mod host_effects;
mod input;
mod lifecycle;
mod loader;
mod logging;
mod runtime;
mod storage;
mod user_content;
mod webgl;
mod worker;

#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: allocation_counter::CountingAllocator =
    allocation_counter::CountingAllocator;

pub use wasm_bindgen as __wasm_bindgen;

#[macro_export]
macro_rules! export_start {
    ($game:ty) => {
        #[allow(unused_imports)]
        use $crate::__wasm_bindgen as wasm_bindgen;

        #[wasm_bindgen::prelude::wasm_bindgen(start)]
        pub fn __engine_start() {
            if let Err(error) = $crate::run::<$game>() {
                $crate::__engine_wasm_log_error(&format!("engine wasm startup failed: {error:#}"));
                panic!("engine wasm startup failed: {error:#}");
            }
        }

        /// Entry point of an engine Web Worker (ADR 0022); not for pages.
        #[doc(hidden)]
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub fn __engine_worker_main(name: String, start: wasm_bindgen::JsValue) {
            $crate::worker_main::<$game>(name, start);
        }
    };
}

#[doc(hidden)]
pub use worker::remote::worker_main;

pub fn run<G: Game>() -> anyhow::Result<()> {
    logging::install();
    // The start function also runs when an engine Web Worker instantiates
    // its copy of the game; the worker entry point takes over there.
    if worker::engine_in_worker() {
        return Ok(());
    }
    install_panic_hook();
    runtime::run::<G>()
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        diagnostics::Diagnostics::new().panic(info);
    }));
}

#[doc(hidden)]
pub fn __engine_wasm_log_error(message: &str) {
    diagnostics::Diagnostics::shell_init_failed(message);
}
