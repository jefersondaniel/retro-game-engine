//! Native launcher for the checked minimal-game tutorial.

#[cfg(any(feature = "native", target_arch = "wasm32", feature = "libretro"))]
use minimal_game_snippet as my_game;

// ANCHOR: native-main
engine::run!(my_game::MinimalGame);
// ANCHOR_END: native-main
