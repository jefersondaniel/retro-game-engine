//! Desktop launcher for this course checkpoint.

#[cfg(any(feature = "native", target_arch = "wasm32", feature = "libretro"))]
use course_01 as my_game;

// ANCHOR: launcher
engine::run!(my_game::Course);
// ANCHOR_END: launcher
