# rge-libretro

`rge-libretro` turns a game into a core, a library loaded by a
frontend. The frontend decides when to run each frame, supplies input
and plays the audio. The core can draw with OpenGL or on the CPU.

Depend on `rge-engine` as `engine`. In your game's `Cargo.toml`, add
`libretro = ["engine/libretro"]` under `[features]` and enable the
game's `libretro` feature for the library build. Without it,
`engine::run!` omits the entry points the frontend needs to load the core.
You don't need to depend on this crate directly.

[Build the core](https://jefersondaniel.com/retro-game-engine/tutorials/create-a-libretro-core/)
and load it with an `.rge` content file. If the library loads but
pictures are missing, check the folder containing that file. The core
looks for game assets there, even when the library lives elsewhere.

A Linux test frontend checked pixels, input, audio samples and graphics
recovery with OpenGL ES. A CPU test checked a saved score after
reloading. Game saves work independently of frontend save states,
which are unsupported along with rewind and run-ahead. See
[core settings and troubleshooting](https://jefersondaniel.com/retro-game-engine/advanced/libretro/).
