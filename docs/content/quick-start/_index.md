+++
title = "Quick Start"
template = "index.html"
+++

This path gives you two first wins: run and modify an existing example, then
create a minimal game crate that uses the same public `Game` API.

## Prerequisites

Install a recent Rust toolchain. For wasm runs, add the target and install
`wasm-bindgen-cli`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
```

For the docs site itself, install Zola and run `zola --root docs serve`.

## Run An Existing Example

Start with the smallest visible example:

```bash
cargo run -p clear-color --features native
```

Expected success signal: a native window opens and clears to a dark color. If a
desktop display is unavailable, the native host reports the missing surface as a
host error instead of pretending it rendered.

Now change the clear color in `examples/clear-color/src/lib.rs`:

```rust
ctx.renderer.set_clear_color(Color::rgb(0.12, 0.20, 0.28));
```

Run the command again. The visible color should change without any host-specific
game code.

## Run The Same Example In Wasm

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`. Serve the workspace root so
root-relative asset paths such as `/examples/assets/...` work for larger
examples.

## Create A Minimal Game Crate

The checked tutorial crate at `docs/snippets/minimal-game` shows the minimal
shape. Its game module imports the public prelude, implements `Game`, sets a
title and logical resolution, and clears the renderer:

```rust
//! Minimal checked tutorial game used by the Quick Start.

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
```

Check it with:

```bash
cargo check -p minimal-game-snippet
```

For an application crate, add a thin `src/main.rs` wrapper:

```rust
engine::run!(minimal_game_snippet::MinimalGame);
```

The wrapper is host packaging. The `Game` implementation stays shared.

## Troubleshooting

- Desktop launch requires `--features native`.
- Wasm needs `wasm-bindgen-cli` and a server rooted at the workspace.
- Browser audio examples need a click, tap, or configured key press before playback.
- Mobile and libretro are compile seams for these examples until visible runtimes are implemented and verified.

Next, read [Game Lifecycle](/concepts/game-lifecycle/) and browse the
[examples gallery](/examples/).
