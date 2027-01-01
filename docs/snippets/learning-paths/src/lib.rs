//! Checked examples for the separate scrolling and networking lessons.
//! The networking programs have their own desktop launchers.

// ANCHOR: friends-module
pub mod friends;
// ANCHOR_END: friends-module
pub mod internet;
mod scrolling;

pub use scrolling::ScrollingLevelGame;

#[cfg(any(target_arch = "wasm32", feature = "native", feature = "libretro"))]
mod host_entry {
    use super::ScrollingLevelGame;

    engine::run!(ScrollingLevelGame);
}
