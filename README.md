# retro-game-engine

A Rust library for 2D games with a pixel-art or retro look. You write the game
once, and it runs on the desktop (Linux, Windows, macOS), in a web browser, on
Android and iOS, and inside RetroArch.

**[Read the documentation →](https://jefersondaniel.com/retro-game-engine/)**

## Quick Start

### 1. Install the tools

Install Rust 1.91 or newer with [rustup](https://rustup.rs). Then install
`rge-cli`, which adds the `cargo rge` command that builds your game for the
browser and packages it for phones:

```bash
cargo install rge-cli --locked
```

On Linux the desktop build also needs a C compiler, `pkg-config`, and the
sound and gamepad libraries:

```bash
sudo apt install build-essential pkg-config libasound2-dev libudev-dev   # Debian, Ubuntu
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel      # Fedora
```

On Windows, accept the C++ build tools rustup's installer offers. On macOS,
run `xcode-select --install` if Apple's Command Line Tools are missing.

### 2. Create a game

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
engine = { package = "rge-engine", version = "0.11.0" }
```
<!-- x-release-please-end -->

The engine is the [`rge-engine`](https://crates.io/crates/rge-engine) crate,
and in your code it is called `engine`. The `native` feature turns on the
desktop and phone window code.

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

### 3. Run it

```bash
cargo run --features native
```

A window titled **Minimal Game** opens. `new` runs once when the game starts,
and `frame` runs about 60 times per second; that is where your game reads
input and draws.

### 4. Run it in the browser

```bash
rustup target add wasm32-unknown-unknown
cargo rge web --serve
```

The first time, `cargo rge` stops and prints the exact
`cargo install wasm-bindgen-cli …` line to run; run it, then run
`cargo rge web --serve` again and open <http://127.0.0.1:3000/>.

## Next Steps

- The [Quick Start](https://jefersondaniel.com/retro-game-engine/quick-start/)
  continues from here: it puts a picture on the screen and moves it.
- [Tutorials](https://jefersondaniel.com/retro-game-engine/tutorials/) build a
  small game step by step.
- Run your game on
  [Android](https://jefersondaniel.com/retro-game-engine/advanced/android/),
  [iOS](https://jefersondaniel.com/retro-game-engine/advanced/ios/) or
  [RetroArch](https://jefersondaniel.com/retro-game-engine/advanced/libretro/).
- [Concepts](https://jefersondaniel.com/retro-game-engine/concepts/) explain
  drawing, sound, input, files and saves.
- [Examples](https://jefersondaniel.com/retro-game-engine/examples/) you can
  play in the browser, and the
  [API reference](https://jefersondaniel.com/retro-game-engine/reference/).

## Contributing

To work on the engine itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
