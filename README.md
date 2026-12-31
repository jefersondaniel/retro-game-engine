# retro-game-engine

**Simple 2D games should run on any device.** retro-game-engine is a Rust
library for 2D games that stay fast on cheap hardware: old Android phones,
low-end ARMv7 boards, handhelds and TV sticks. The same game also runs on a
desktop, in a browser and on an iPhone.

Write your game once as plain Rust, and it runs on:

- **Desktop:** Linux, Windows and macOS
- **Web:** browsers with WebAssembly and WebGL
- **Phones:** Android 5.1 and newer, and iOS 15 and newer
- **RetroArch:** as a libretro core
- **PlayStation Vita (experimental):** tested in an emulator only so far

### Built for weak hardware

- **Tested on cheap 32-bit ARM devices,** not just desktops.
- **A CPU renderer** for devices with no graphics chip or no working graphics
  driver, optimized for low-end processors: it keeps its work in the
  processor's cache and uses vector instructions, such as ARM's NEON. It runs
  on TV sticks as small as a dual-core Allwinner H133.
- **A sound mixer tuned the same way,** with vector instructions in its inner
  loops.
- **Small fixed resolutions,** such as 320×180, scaled to fit any screen,
  with whole-number scaling when you want crisp pixels.
- **Asset requests that return at once,** and background workers for heavy
  jobs where the platform has them.
- **No custom shaders, on purpose.** Effects come from a fixed set: blend
  modes, colour effects (tint, grey, invert, add) and palette swaps, so every
  renderer, from a phone's GPU to the CPU renderer, supports the same effects.

### What it gives you

- **Drawing:** sprites, sprite-sheet animation, layers with a camera, palettes
  and recolouring, blending, text with TrueType or pixel fonts.
- **Sound:** effects, looping music, volume groups, and sound your game
  generates itself.
- **Input:** keyboard, gamepads, mouse and touch, for several players.
- **Saves:** settings and progress, on every platform.
- **`cargo rge`:** exports your game for the web and packages it for Android
  and iOS.

**[Read the documentation →](https://jefersondaniel.com/retro-game-engine/)**

## Quick Start

### 1. Install the tools

Install Rust 1.91 or newer with [rustup](https://rustup.rs).

On Linux, also install a C compiler, `pkg-config`, and the sound and gamepad
libraries the desktop build links against:

```bash
sudo apt install build-essential pkg-config libasound2-dev libudev-dev   # Debian, Ubuntu
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel      # Fedora
```

On Windows, accept the C++ build tools rustup's installer offers. On macOS,
run `xcode-select --install` if Apple's Command Line Tools are missing.

Then install `rge-cli`, which adds the `cargo rge` command that builds your
game for the browser and packages it for phones:

```bash
cargo install rge-cli --locked
```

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
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
anyhow = "1"
engine = { package = "rge-engine", version = "0.12.1" }
```
<!-- x-release-please-end -->

The engine is the [`rge-engine`](https://crates.io/crates/rge-engine) crate,
and in your code it is called `engine`. The `native` feature turns on the
desktop and phone window code, and `libretro` builds a RetroArch core.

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
and `frame` runs once for every frame drawn; that is where your game reads
input and draws. Frames come at the display's rate, so for movement in pixels
per second, multiply the speed by `ctx.dt.as_secs_f32()`.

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
  play in the browser, and a demo to download for Linux, Windows and the
  [PlayStation Vita](https://jefersondaniel.com/retro-game-engine/advanced/playstation-vita/)
  on the [releases page](https://github.com/jefersondaniel/retro-game-engine/releases).
- The
  [API reference](https://jefersondaniel.com/retro-game-engine/reference/).

## Contributing

To work on the engine itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
