# Wasm Example Shell

This directory is a shared static shell for running examples in a browser. It is not a Rust crate and should not contain per-example game logic.

The shorter route builds an example with its assets into its own directory and serves it, with no shell to share (ADR 0103):

```bash
cargo rge web -p clear-color --serve
```

The commands below build into this shell by hand instead.

Generated `wasm-bindgen` output goes in `examples/wasm/target/`, which is ignored by git.

## Build

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

For another example, replace `clear-color` and `clear_color.wasm` with that package and output name, such as `bitmap-font-mugen` and `bitmap_font_mugen.wasm`.

Game-like regression smoke target:

```bash
cargo build --target wasm32-unknown-unknown -p bouncing-sprite --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Logical-viewport smoke target:

```bash
cargo build --target wasm32-unknown-unknown -p logical-viewport --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/logical_viewport.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Resize the browser window or containing page area, press `V` to toggle the logical viewport mode, and move the pointer across the content and bars. The canvas presentation size should stay host-owned while the active logical viewport, projection, clips, and pointer coordinates update.

For high-DPI/backing-store smoke testing, run `logical-viewport` on a high-DPI display or adjust browser zoom. The CSS/presentation canvas size should not change, while `canvas.width` / `canvas.height` in devtools may be larger than the presentation size after private device-pixel-ratio scaling and host/pixel-budget clamping. The HUD should continue to report logical pointer coordinates only over projected content, bars should stay outside logical space, and `V` viewport toggles should affect rendering immediately and input on the next sample.

For high-DPI text smoke testing, build `text-hud` with the same shell commands. TTF text should keep its logical layout while appearing sharper on high-DPI output, and the `TextSnap::Never` label should move smoothly instead of snapping to physical pixels.

The shell imports `./target/wasm_example.js`, matching Bevy's shared `examples/wasm/` pattern.
Serving the workspace root lets examples fetch committed assets through origin-root-relative paths such as `/examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png`.
Input and audio examples expect the canvas to own focus. Click, tap, or press a key declared by that example's `KeyboardBinding` table before using keyboard controls or hearing WebAudio playback; the engine has no implicit gameplay keyboard layout. Pointer/touch input is scoped to the canvas surface.
Diagnostics from startup failures, frame errors, asset fetch/decode failures, WebAudio unlock state, and explicit `HostEffect::ReportError` messages are written to the browser developer console.

## Troubleshooting

- Blank page with missing `wasm_example.js`: run the `cargo build` and `wasm-bindgen` commands above so `examples/wasm/target/wasm_example.js` exists, then reload the page.
- Asset `404` or fetch failure: serve the workspace root with `python3 -m http.server 3000 --bind 0.0.0.0 --directory .` and open `http://localhost:3000/examples/wasm/`. Serving only `examples/wasm/` prevents root-relative asset paths such as `/examples/assets/...` from resolving.
- Browser audio locked: click, tap, or press a key on the canvas/page. Looping sounds requested before WebAudio unlock start then; one-shot sounds requested before it are dropped, so trigger them again.
- Focus/visibility changes: canvas blur, window blur, hidden tabs, and `pagehide` release held keyboard, pointer, and gamepad state. The next input sample reports one release edge; hidden/pagehide also resets the next delivered frame's `dt` to zero. The engine does not add pause callbacks or pause state, so pause/menu behavior remains game-owned.
