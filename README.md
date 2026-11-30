# retro-game-engine

A Rust library for making 2D games, especially ones with a pixel-art or retro
look: platformers, fighting games, shoot-'em-ups, puzzle and arcade games. You
write your game once, and the same code runs as a desktop app (Linux, Windows,
macOS), in a web browser, on Android and iOS phones, and inside RetroArch.

- **Drawing:** sprites, sprite sheet animation, layers with a camera, text
  with TrueType or pixel fonts, palette recoloring and color effects.
- **Sound:** sound effects, looping music, volume settings, and sound your
  game generates itself.
- **Input:** keyboard, gamepads, mouse and touch, for several players.
- **Files and saves:** loading that never freezes the game, and saved
  settings and progress.
- **Scaling:** pick a fixed resolution such as 320 x 180, and the engine fits
  it to any window or screen.

There is no editor, physics or entity system: your game is plain Rust, and you
add crates for those when you need them.

## Your First Game

Create a game:

```bash
cargo new --lib my-game
cd my-game
```

Replace `Cargo.toml` with:

<!-- x-release-please-start-version -->
```toml
[package]
name = "my-game"
edition = "2021"

[features]
native = ["engine/native"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
engine = { package = "rge-engine", version = "0.10.1" }
```
<!-- x-release-please-end -->

The engine is the [`rge-engine`](https://crates.io/crates/rge-engine) crate,
and its library is called `engine`. `native` turns on the desktop and phone
window code.

Replace `src/lib.rs` with:

```rust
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

Create `src/main.rs` with one line:

```rust
engine::run!(my_game::MinimalGame);
```

On Linux the desktop build also needs a C compiler, `pkg-config`, and the
sound and gamepad libraries:
`sudo apt install build-essential pkg-config libasound2-dev libudev-dev`
(Debian, Ubuntu) or
`sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel`
(Fedora). On macOS, run `xcode-select --install` if Apple's Command Line Tools
are missing.

Run it:

```bash
cargo run --features native
```

A window titled **Minimal Game** opens. `new` runs once when the game starts,
and `frame` runs about 60 times per second; that is where your game reads
input and moves things.

## Learn More

The [documentation](https://jefersondaniel.com/retro-game-engine/) takes it
from here: a quick start that puts a moving picture on screen and runs it in
the browser, tutorials that build a small game, guides for Android, iOS and
RetroArch, the API reference, and examples you can play in the browser.

## Contributing

To work on the engine itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
