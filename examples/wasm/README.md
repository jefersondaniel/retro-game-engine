# Wasm Example Shell

This directory is a shared static shell for running examples in a browser. It is not a Rust crate and should not contain per-example game logic.

Generated `wasm-bindgen` output goes in `examples/wasm/target/`, which is ignored by git.

## Build

```bash
cargo build --target wasm32-unknown-unknown -p clear-color
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory examples/wasm
```

Open `http://localhost:3000`.

The shell imports `./target/wasm_example.js`, matching Bevy's shared `examples/wasm/` pattern.
