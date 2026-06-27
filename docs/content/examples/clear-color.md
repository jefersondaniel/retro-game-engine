+++
title = "Clear Color"
description = "Clears the output to a fixed color."
template = "example.html"
[extra]
package = "clear-color"
wasm = true
native = true
mobile = false
libretro = false
+++

Clears the output to a fixed color.

## Host Support

| Host | Status |
|---|---|
| Web / wasm | Supported by current verification |
| Native desktop | Supported by current verification |
| Mobile | Not a visible runtime yet: The mobile host runner is compile-only in plan 0001. |
| Libretro | Not a visible runtime yet: The libretro host runner is compile-only in plan 0001. |

## Run In Browser

<div class="example-runner" data-example="clear-color">
  <canvas id="engine-canvas" tabindex="0" aria-label="Clear Color canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with `./scripts/build_wasm_gallery.sh clear-color` or use the shared shell commands below.</p>
</div>

Browser audio and keyboard input require a user gesture. Click or focus the canvas before testing controls. Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p clear-color --features native
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Silent browser audio: interact with the page/canvas and trigger the sound again; pre-unlock sounds are suppressed rather than queued.
- Mobile and libretro entries are compile seams until those runtimes have visible verification.

## Source Tabs

The shared `Game` implementation is listed first. Thin host wrappers and helper modules are separated so game logic is not confused with packaging code.

### Source Tab: Shared game logic

`examples/clear-color/src/lib.rs`

```rust
//! Clears the output to a fixed color.

#![allow(dead_code)]

use engine::prelude::*;

pub struct ClearColor;

impl Game for ClearColor {
    fn config() -> GameConfig {
        GameConfig {
            title: "Clear Color",
            internal_resolution: uvec2(640, 360),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.11, 0.18));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(ClearColor);

```

### Source Tab: Thin native wrapper

`examples/clear-color/src/main.rs`

```rust
//! Native launcher for the shared clear-color example.

engine::run!(clear_color::ClearColor);

```
