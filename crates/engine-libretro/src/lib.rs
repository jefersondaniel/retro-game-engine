//! Libretro frontend-owned runtime for the shared Game contract.
//!
//! The exported core is a Send metadata proxy; engine state remains on its
//! creating thread. Frontends own context creation, output, input and pacing.
#![cfg(not(target_arch = "wasm32"))]

mod audio;
mod core;
mod input;
mod loader;
mod logging;
mod runtime;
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

fn geometry(size: engine_core::UVec2) -> libretro::GameGeometry {
    libretro::bounded_game_geometry(size.x, size.y, runtime::MAX_GEOMETRY, runtime::MAX_GEOMETRY)
}
