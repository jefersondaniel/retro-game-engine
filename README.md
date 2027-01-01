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

The desktop game needs a display and a working audio output device,
even before you add sound. You can install the browser tools after
opening your first window.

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
engine = { package = "rge-engine", version = "0.14.0" }
```
<!-- x-release-please-end -->

The engine is the [`rge-engine`](https://crates.io/crates/rge-engine) crate,
and in your code it is called `engine`. The `native` feature turns on the
desktop and phone window code, and `libretro` builds a RetroArch core.

Start with an empty blue window. Replace `src/lib.rs` with:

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

Create `src/main.rs` with one line:

```rust
engine::run!(my_game::Course);
```

### 3. Run it

```bash
cargo run --features native
```

A blue window opens. `new` sets it up once. `frame` is where you read
input and change the game as time passes.

The [Quick Start](https://jefersondaniel.com/retro-game-engine/quick-start/)
adds a character to this window. Keep your `Cargo.toml` and `src/main.rs`.
Download the asset pack there and use its complete `src/lib.rs`.

### 4. Run it in the browser

```bash
cargo install rge-cli --locked
rustup target add wasm32-unknown-unknown
cargo rge web --serve
```

If the matching `wasm-bindgen` is missing, run the exact install
command printed in the terminal. Repeat `cargo rge web --serve` and
open <http://127.0.0.1:3000/>.

## Next Steps

- [Put a character in the window](https://jefersondaniel.com/retro-game-engine/quick-start/).
- [Make it walk, collect coins and play another round](https://jefersondaniel.com/retro-game-engine/tutorials/).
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
