# rge-engine

Use `rge-engine` to write a 2D game in Rust. Implement `Game` once for
desktop, Android, iOS, the web and libretro. The API can still change.

Add this package as `engine`. Cargo brings in the core, renderer and audio
crates as needed. For an optional two-player connection, add the beta
[rge-net](https://jefersondaniel.com/retro-game-engine/concepts/networking/)
crate separately.

## Open a window

Install Rust and the [desktop build tools](https://jefersondaniel.com/retro-game-engine/quick-start/#install-the-tools).
The desktop host needs a display and an audio output device.

```sh
cargo new --lib my-game
cd my-game
```

The library holds the game. A separate desktop program starts it.
Replace the contents of `Cargo.toml` with the following.

<!-- x-release-please-start-version -->
```toml
[package]
name = "my-game"
edition = "2021"

[dependencies]
anyhow = "1"
engine = { package = "rge-engine", version = "0.15.0" }

[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]
```
<!-- x-release-please-end -->

Put the game in `src/lib.rs`. It needs no asset files.

<!-- BEGIN COMPILED: blank-game -->

```rust
use engine::prelude::*;

pub struct Course;

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: blank-game -->

Create `src/main.rs` for the desktop launcher. Rust spells the package
name `my-game` with an underscore here.

<!-- BEGIN COMPILED: launcher -->

```rust
engine::run!(my_game::Course);
```
<!-- END COMPILED: launcher -->

Run the game from the folder containing `Cargo.toml`.

```sh
cargo run --features native
```

The game sets a blue background in `new` and leaves it unchanged in
`frame`. If the launcher asks for the native feature, check both the
`[features]` section and the flag on the run command.

The [Quick Start](https://jefersondaniel.com/retro-game-engine/quick-start/)
adds a picture and builds the browser version. The
[course](https://jefersondaniel.com/retro-game-engine/tutorials/)
makes the character walk, collect coins and play another round.

Licensed under MIT or Apache-2.0, at your option.
