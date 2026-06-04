# Wasm Example Shell

This directory is a shared static shell for running examples in a browser. It is not a Rust crate and should not contain per-example game logic.

Generated `wasm-bindgen` output goes in `examples/wasm/target/`, which is ignored by git.

## Build

```bash
cargo build --target wasm32-unknown-unknown -p clear-color
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

For another example, replace `clear-color` and `clear_color.wasm` with that package and output name, such as `bitmap-font-mugen` and `bitmap_font_mugen.wasm`.

Game-like regression smoke target:

```bash
cargo build --target wasm32-unknown-unknown -p bouncing-sprite
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Logical-viewport smoke target:

```bash
cargo build --target wasm32-unknown-unknown -p logical-viewport
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/logical_viewport.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Resize the browser window or containing page area, press `V` to toggle the logical viewport mode, and move the pointer across the content and bars. The canvas presentation size should stay host-owned while the active logical viewport, projection, clips, and pointer coordinates update.

The shell imports `./target/wasm_example.js`, matching Bevy's shared `examples/wasm/` pattern.
Serving the workspace root lets examples fetch committed assets through origin-root-relative paths such as `/examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png`.
Input and audio examples expect the canvas to own focus. Click, tap, or press a key declared by that example's `KeyboardBinding` table before using keyboard controls or hearing WebAudio playback; the engine has no implicit gameplay keyboard layout. Pointer/touch input is scoped to the canvas surface.
Diagnostics from startup failures, frame errors, unsupported reset requests, and explicit `HostEffect::ReportError` messages are written to the browser developer console.
