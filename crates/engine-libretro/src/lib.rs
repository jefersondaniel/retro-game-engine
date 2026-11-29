//! Libretro frontend-owned runtime for the shared Game contract.
//!
//! The exported core is a Send metadata proxy; engine state remains on its
//! creating thread. Frontends own context creation, output, input and pacing.
//!
//! A core draws with OpenGL in a context the frontend creates, or on the CPU
//! into a frame it hands the frontend (`soft.rs`). `core.rs` chooses, from
//! the core option "Renderer" and from what the frontend offers (ADR 0095).
//!
//! The frame may have fewer pixels than the game's logical size: the core
//! option "Output size" and, on `Auto`, the screen decide (ADR 0100;
//! `output_size.rs`, `output_plan.rs`, `screen_watch.rs`, `screen_probe.rs`).
//! Such a frame's scene may be drawn larger and scaled down to it with
//! OpenGL, as the core option "Output quality" says (ADR 0101;
//! `output_quality.rs`).
#![cfg(not(target_arch = "wasm32"))]

mod audio;
mod core;
mod input;
mod loader;
mod logging;
mod output_plan;
mod output_quality;
mod output_size;
mod runtime;
mod screen_probe;
mod screen_watch;
mod soft;
#[doc(hidden)]
pub use core::EngineCore;
#[doc(hidden)]
pub use libretro as __libretro;

#[macro_export]
macro_rules! export_core {
    ($game:ty) => {
        $crate::__libretro::export_core!($crate::EngineCore::<$game>::default());
    };
}
