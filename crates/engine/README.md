# rge-engine

A portable 2D Rust game engine. A game implements one `Game`, and the same
code runs on native desktop (Linux, macOS, Windows), Android and iOS apps, the
web (wasm) and libretro frontends such as RetroArch.

This is the crate a game depends on. Its library is called `engine`, so code
says `engine::…`. The other `rge-*` crates are its parts: hosts, renderers and
audio, pulled in as needed. Two are in beta and a game adds them itself:
[rge-net](https://crates.io/crates/rge-net) connects two players, and
[rge-vita](https://crates.io/crates/rge-vita) runs a game on the PlayStation Vita.

<!-- x-release-please-start-version -->
```toml
[dependencies]
rge-engine = "0.13.0"

[features]
# The desktop and mobile host, for `cargo run --features native`.
native = ["rge-engine/native"]
# A libretro core instead.
libretro = ["rge-engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]
```
<!-- x-release-please-end -->

```rust,ignore
use engine::prelude::*;

pub struct MinimalGame;

impl Game for MinimalGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Minimal Game",
            internal_resolution: uvec2(320, 240),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.10, 0.14));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        Ok(())
    }
}

engine::run!(MinimalGame);
```

The [documentation](https://jefersondaniel.com/retro-game-engine) has a
quick start, tutorials, concepts, the API reference and examples that run in
the browser. The source is on
[GitHub](https://github.com/jefersondaniel/retro-game-engine).

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
