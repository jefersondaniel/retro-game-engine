+++
title = "Clear Color"
description = "Clears the output to a fixed color."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "clear-color"
wasm = true
native = true
mobile = false
libretro = false
+++

Clears the output to a fixed color.

## What To Expect

A window or canvas clears to a fixed dark blue color. No input or assets are required.

## What This Teaches

- The complete `Game` lifecycle with no retained items
- Logical resolution and clear color
- One shared game implementation with a thin native wrapper

## Host Support

| Host | Status |
|---|---|
| Web / wasm | Declared build support; see release verification for runtime evidence |
| Native desktop | Declared build support; see release verification for runtime evidence |
| Mobile | Not a visible runtime yet: The mobile host runner is compile-only in plan 0001. |
| Libretro | Not a visible runtime yet: The libretro host runner is compile-only in plan 0001. |

## Run In Browser

<div class="example-runner" data-example="clear-color">
  <canvas id="engine-canvas" tabindex="0" aria-label="Clear Color canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh clear-color</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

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
- Missing `python3`: use an equivalent static server that serves the workspace root.
- Mobile and libretro entries are compile seams until those runtimes have visible verification.

## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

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

### Source File: Thin native wrapper

`examples/clear-color/src/main.rs`

```rust
//! Native launcher for the shared clear-color example.

engine::run!(clear_color::ClearColor);

```
