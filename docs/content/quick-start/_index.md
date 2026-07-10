+++
title = "Quick Start"
template = "index.html"
+++

This tutorial gives you two concrete wins. First you run and modify a real
example. Then you create a new crate that uses the same `Game` implementation
for native desktop and the browser.

The engine is currently a prototype workspace dependency rather than a published
crates.io package. Install Git, clone the repository, and enter its root:

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo metadata --no-deps --format-version 1
```

The final command should print workspace metadata that includes `engine-core`
and `clear-color`. All remaining commands run from this repository root, and the
new game also lives in this checkout.

## Prerequisites

Install a recent stable Rust toolchain. Check the tools that the native path
needs:

```bash
rustc --version
cargo --version
```

The native host also needs the normal desktop windowing, OpenGL, controller,
and audio development libraries for your operating system. If those are
missing, Cargo reports the system package that could not be found.

For the optional browser path, add the wasm target, install the CLI version that
matches this workspace, and make sure Python 3 is available for local serving:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.122 --locked
python3 --version
```

## 1. Run An Existing Example

Start with the smallest visible example:

```bash
cargo run -p clear-color --features native
```

Expected success signal: a native window opens and clears to a dark color. If a
desktop display is unavailable, the native host reports the missing surface as a
host error instead of pretending it rendered. The current native host also
opens its default audio device during startup, even for a silent game; a machine
without a compatible device reports that startup error explicitly.

The example has one shared game module at `examples/clear-color/src/lib.rs`.
Change its clear color:

```rust
ctx.renderer.set_clear_color(Color::rgb(0.12, 0.20, 0.28));
```

Run the command again. The visible color should change without any host-specific
game code. You have now edited the same `Game` implementation used by every
host target.

### What the example establishes

- `GameConfig` describes startup intent such as title and logical resolution.
- `Game::new` initializes game state and retained engine resources once.
- `Game::frame` is the only per-frame callback.
- `engine::run!(ClearColor)` selects host glue at compile time.

The example has a three-line native `main.rs`, but it contains no game logic.
That thin wrapper is packaging, not a second game.

## 2. Run The Same Example In Wasm

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`. Serve the workspace root so
root-relative asset paths such as `/examples/assets/...` work for larger
examples. Expected success signal: the browser canvas shows the same clear
color as the native window.

## 3. Create A Minimal Game Crate

Create a package inside this workspace:

```bash
cargo new --lib my-game
```

Cargo adds the package to the workspace. Replace `my-game/Cargo.toml` with:

```toml
[package]
name = "my-game"
version = "0.1.0"
edition = "2021"

[features]
default = []
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
anyhow = "1.0"
engine = { path = "../crates/engine" }
```

The local host features forward to the engine facade. Declaring `libretro` also
enables the provisional libretro compile branch without unknown-feature
warnings; it is a feature branch, not a distinct Rust target. Do not combine it
with wasm/mobile builds. The `cdylib` library kind gives browser and
library-style hosts an exported artifact, while `rlib` lets the native launcher
link the shared game.

Replace `my-game/src/lib.rs` with the compiled tutorial block below.

<!-- BEGIN COMPILED: minimal-game::game -->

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

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.10, 0.14));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(MinimalGame);
```
<!-- END COMPILED: minimal-game::game -->

Add the native packaging wrapper at `my-game/src/main.rs`:

<!-- BEGIN COMPILED: minimal-game::native-main -->

```rust
engine::run!(my_game::MinimalGame);
```
<!-- END COMPILED: minimal-game::native-main -->

Run your game:

```bash
cargo run -p my-game --features native
```

Expected success signal: a window titled **Minimal Game** opens at a 320x240
logical resolution and clears to dark blue-gray.

The checked tutorial fixture at `docs/snippets/minimal-game` has this exact
shape. CI compiles both the shared library target and its native launcher.

## 4. Build Your New Game For Wasm

```bash
cargo build --target wasm32-unknown-unknown -p my-game --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/my_game.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`. The shared browser shell imports
the generated files from `examples/wasm/target/`; those files are ignored build
output and must not be committed.

## Understand The Minimal Game

`MinimalGame` is ordinary Rust state. A real game stores positions, timers,
asset handles, and retained item IDs in this struct.

`Game::config()` runs before subsystem construction. It declares values the host
needs up front. `Game::new(ctx)` receives initialized services and is the normal
place to submit asset loads and create layers or items. `Game::frame(ctx)` reads
the current input snapshot, advances game state using `ctx.dt`, and mutates
retained resources.

The engine does not call a separate fixed update. If your game needs a fixed
simulation tick, implement an accumulator in game/helper code and keep rendering
inside the one frame callback.

## Troubleshooting

- `package believes it's in a workspace when it's not`: ensure `my-game` is
  listed in the root `Cargo.toml` workspace members array.
- Desktop launch requires `--features native`; the local feature must forward
  to `engine/native` as shown above.
- Every current native launch opens the default audio device. A headless or
  container environment may need a real/forwarded audio device as well as a
  display.
- Wasm needs `wasm-bindgen-cli` and a server rooted at the workspace.
- If `python3` is unavailable, use an equivalent static server that serves the
  repository root (for example `python -m http.server 3000` on installations
  where Python 3 is named `python`).
- Missing `my_game.wasm`: Cargo converts the package hyphen to an underscore in
  the Rust artifact name.
- Browser audio examples need a click, tap, or configured key press before playback.
- Mobile and libretro are compile seams for these examples until visible runtimes are implemented and verified.

To check the provisional libretro compile stub without claiming a runnable core:

```bash
cargo check -p my-game --features libretro --lib
```

## Continue

Read [Game Lifecycle](/concepts/game-lifecycle/) next, then
[FrameContext](/concepts/frame-context/) and [Input](/concepts/input/). When you
want to add visible content, continue through [Assets and Loading](/concepts/assets-loading/),
[Layers and Transforms](/concepts/layers-transforms/), and
[Atlases and Sprites](/concepts/atlases-sprites/).
