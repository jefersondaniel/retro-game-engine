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

For another example, replace `clear-color` and `clear_color.wasm` with that package and output name, such as `sprite-animation` and `sprite_animation.wasm`.

The shell imports `./target/wasm_example.js`, matching Bevy's shared `examples/wasm/` pattern.
Serving the workspace root lets examples fetch committed assets through origin-root-relative paths such as `/examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png`.
Input and audio examples expect the canvas to own focus. Click, tap, or press a mapped key on the canvas before using keyboard controls or hearing WebAudio playback; pointer/touch input is scoped to the canvas surface.
