# Examples

Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.

This README is generated from per-example `[package.metadata.example]` blocks. To update it, run:

```bash
cargo run -p docs-generator -- generate
```

## Basics

Small examples that introduce one engine concept at a time.

Example | Description | Web | Native | Mobile | Libretro
--- | --- | --- | --- | --- | ---
[`bitmap-font-mugen`](./bitmap-font-mugen) | Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader. | Yes | Yes | No (The mobile host runner is compile-only for this font-format slice.) | No (The libretro host runner is compile-only for this font-format slice.)
[`blend-clip`](./blend-clip) | Demonstrates blend modes, clipping, and per-item color transforms. | Yes | Yes | No (The mobile host runner is compile-only in the current roadmap.) | No (The libretro host runner is compile-only in the current roadmap.)
[`bouncing-sprite`](./bouncing-sprite) | Loads shared Kenney sprite and audio assets for an interactive bounce demo. | Yes | Yes | No (The mobile host runner is compile-only in plan 0002.) | No (The libretro host runner is compile-only in plan 0002.)
[`clear-color`](./clear-color) | Clears the output to a fixed color. | Yes | Yes | No (The mobile host runner is compile-only in plan 0001.) | No (The libretro host runner is compile-only in plan 0001.)
[`custom-loader-atlas`](./custom-loader-atlas) | Loads Kenney TextureAtlas XML through an example-owned custom loader. | Yes | Yes | No (The mobile host runner is compile-only for this loading slice.) | No (The libretro host runner is compile-only for this loading slice.)
[`logical-viewport`](./logical-viewport) | Demonstrates runtime logical viewport changes, projection, and pointer mapping. | Yes | Yes | No (The mobile host runner is compile-only in plan 0021.) | No (The libretro host runner is compile-only in plan 0021.)
[`mesh-basics`](./mesh-basics) | Draws textured meshes from image, atlas-region, and palette-variant sources. | Yes | Yes | No (The mobile host runner is compile-only in plan 0013.02.) | No (The libretro host runner is compile-only in plan 0013.02.)
[`palette-sprite`](./palette-sprite) | Draws a sprite from in-memory indexed pixels with swappable palettes. | Yes | Yes | No (The mobile host runner is compile-only in plan 0013.01.) | No (The libretro host runner is compile-only in plan 0013.01.)
[`platform-scene`](./platform-scene) | Shows layers, resident and streamed audio controls, and a fixed HUD. | Yes | Yes | No (The mobile host runner is compile-only in plan 0002.) | No (The libretro host runner is compile-only in plan 0002.)
[`sprite-animation`](./sprite-animation) | Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet. | Yes | Yes | No (The mobile host runner is compile-only in plan 0005.) | No (The libretro host runner is compile-only in plan 0005.)
[`text-hud`](./text-hud) | Renders and updates HUD text from a Kenney TTF font. | Yes | Yes | No (The mobile host runner is compile-only in plan 0006.) | No (The libretro host runner is compile-only in plan 0006.)

Native examples run through an explicit Cargo feature. Each native launcher is a thin wrapper that calls the same public `engine::run!(ExampleGame)` macro as library-style targets:

```bash
cargo run -p clear-color --features native
```

Every current native launch opens the desktop OS audio device during startup, including silent examples. If no compatible default output device is available, native startup reports that as a host error rather than falling back to a silent backend.

For maintainer smoke coverage, run:

```bash
./scripts/smoke_native_desktop.sh
./scripts/verify_production_desktop.sh
```

## Web Smoke Test

Build any wasm-capable example into the shared static shell:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

The shared shell imports generated `examples/wasm/target/wasm_example.js`, which is ignored build output. Serve the workspace root so root-relative asset paths such as `/examples/assets/...` resolve. Browser runtime diagnostics are written to the developer console.
