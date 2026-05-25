# Examples

Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.

This README is maintained manually until a future docs generator reads `package.metadata.example` from each example crate.

## Basics

Example | Description | Web
--- | --- | ---
[`bouncing-sprite`](./bouncing-sprite) | Loads shared Kenney sprite and audio assets for an interactive bounce demo. | Yes
[`clear-color`](./clear-color) | Clears the output to a fixed color. | Yes

## Web Smoke Test

Build any wasm-capable example into the shared static shell:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

For `bouncing-sprite`, replace the package and wasm path in the first two commands with `bouncing-sprite` and `target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm`.

In the `bouncing-sprite` wasm build, click/focus the canvas to unlock input and audio, then use arrows/WASD to steer, Space/Z to toggle speed, and pointer press/drag to target the sprite. The jump SFX plays when the sprite bounces off an edge after audio is unlocked.

Shared example assets live under [`assets/`](./assets/). They are committed directly so native and wasm examples can load the same logical paths without symlinks or build-time copy steps.
