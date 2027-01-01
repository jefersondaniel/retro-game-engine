# rge-engine

A portable 2D Rust game engine. A game implements one `Game`, and the same
code runs on native desktop (Linux, macOS, Windows), Android and iOS apps, the
web (wasm) and libretro frontends such as RetroArch.

This is the crate a game depends on. Its library is called `engine`, so code
says `engine::…`. The other `rge-*` crates are its parts: hosts, renderers and
audio, pulled in as needed. Two are in beta and a game adds them itself:
[rge-net](https://crates.io/crates/rge-net) connects two players, and
[rge-vita](https://crates.io/crates/rge-vita) runs a game on the PlayStation Vita.

## Open a window

Install Rust and the [desktop build tools](https://jefersondaniel.com/retro-game-engine/quick-start/#install-the-tools).
The desktop host needs a display and an audio output device.

```sh
cargo new --lib my-game
cd my-game
```

Replace `Cargo.toml` with:

<!-- x-release-please-start-version -->
```toml
[package]
name = "my-game"
edition = "2021"

[dependencies]
anyhow = "1"
engine = { package = "rge-engine", version = "0.14.0" }

[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]
```
<!-- x-release-please-end -->

Replace `src/lib.rs` with:

```rust,ignore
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

Create `src/main.rs` with:

```rust,ignore
engine::run!(my_game::Course);
```

Run the game from the folder containing `Cargo.toml`.

```sh
cargo run --features native
```

You should see a blue window. `new` sets up the game. `frame` is
where you can read input and change what is on screen.

The [Quick Start](https://jefersondaniel.com/retro-game-engine/quick-start/)
adds a picture and builds the browser version. The
[course](https://jefersondaniel.com/retro-game-engine/tutorials/)
makes the character walk, collect coins and play another round.

The [documentation](https://jefersondaniel.com/retro-game-engine) has a
quick start, tutorials, concepts, the API reference and examples that run in
the browser. The source is on
[GitHub](https://github.com/jefersondaniel/retro-game-engine).

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
