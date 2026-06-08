# Examples

Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.

This README is maintained manually until a future docs generator reads `package.metadata.example` from each example crate.

## Basics

Example | Description | Web
--- | --- | ---
[`bouncing-sprite`](./bouncing-sprite) | Loads shared Kenney sprite and audio assets for an interactive bounce demo. | Yes
[`bitmap-font-mugen`](./bitmap-font-mugen) | Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader. | Yes
[`blend-clip`](./blend-clip) | Demonstrates blend modes, clipping, and per-item color transforms. | Yes
[`clear-color`](./clear-color) | Clears the output to a fixed color. | Yes
[`custom-loader-atlas`](./custom-loader-atlas) | Loads Kenney TextureAtlas XML through an example-owned custom loader. | Yes
[`logical-viewport`](./logical-viewport) | Demonstrates runtime logical viewport changes, projection, and pointer mapping. | Yes
[`mesh-basics`](./mesh-basics) | Draws textured meshes from image, atlas-region, and palette-variant sources. | Yes
[`palette-sprite`](./palette-sprite) | Draws a sprite from in-memory indexed pixels with swappable palettes. | Yes
[`platform-scene`](./platform-scene) | Shows layers, resident and streamed audio controls, and a fixed HUD. | Yes
[`sprite-animation`](./sprite-animation) | Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet. | Yes
[`text-hud`](./text-hud) | Renders and updates HUD text from a Kenney TTF font. | Yes

## Web Smoke Test

Build any wasm-capable example into the shared static shell:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

For `bitmap-font-mugen`, `blend-clip`, `bouncing-sprite`, `custom-loader-atlas`, `mesh-basics`, `palette-sprite`, `sprite-animation`, or `text-hud`, replace the package and wasm path in the first two commands with the package name and matching snake-case wasm file, such as `target/wasm32-unknown-unknown/debug/bitmap_font_mugen.wasm`.

For a game-like regression smoke target, use `bouncing-sprite`:

```bash
cargo build --target wasm32-unknown-unknown -p bouncing-sprite
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For `logical-viewport`, use:

```bash
cargo build --target wasm32-unknown-unknown -p logical-viewport
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/logical_viewport.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

In the `bouncing-sprite` wasm build, click/focus the canvas to unlock input and audio, then use arrows to steer, Space to toggle speed, and pointer press/drag to target the sprite. The jump SFX plays when the sprite bounces off an edge after audio is unlocked.

In the `platform-scene` wasm build, click/focus the canvas and use Left/Right arrows to move the character, Space to jump, and P to pause/resume long-running audio. For browser gamepad smoke testing, P1 and P2 Left/Right/A/B controls are bound to the same actions so a pad exposed by the browser as slot 0 or slot 1 can move, jump, and toggle audio pause in this single-character demo. The first movement starts streamed MP3 background music after audio unlock; touching the gem plays the WAV SFX once and starts a resident OGG intro->loop fixture. The MP3 uses whole-file looping, not a loop region. Jumping plays the OGG SFX. The world layer scrolls with a game-owned `Transform2D`; the HUD stays fixed. Browser runtime diagnostics are reported to the developer console.

In the `logical-viewport` wasm build, resize the browser window or containing page area, press `V` to toggle the logical viewport mode, and move the pointer across the content and bars. The colored edge markers should stay inside the active logical viewport, while the HUD reports logical coordinates only over projected content and `outside logical viewport` over bars.

For a high-DPI/backing-store smoke, run the `logical-viewport` commands above on a high-DPI display or change browser zoom. The CSS/presentation canvas size should stay unchanged, but browser devtools may show a larger `canvas.width` / `canvas.height` drawing buffer after host limit and pixel-budget clamping. Pointer coordinates in the HUD remain logical; bars stay outside logical space; generated `examples/wasm/target/` files are build output and remain ignored.

For high-DPI text smoke, build `text-hud` the same way. TTF HUD text should stay the same logical size while rasterizing more sharply on high-DPI output, and the moving `TextSnap::Never` label should keep smooth fractional motion.

Wasm runtime diagnostics are console-first. If the shared shell is blank, check the browser developer console for missing `examples/wasm/target/wasm_example.js`, startup/frame errors, asset fetch/decode failures, WebAudio unlock messages, and `HostEffect::ReportError` output. Serve the workspace root so root-relative example asset paths resolve. Browser blur/hidden/pagehide releases held input; hidden/pagehide also resets the next frame `dt` to zero without adding a game-facing pause callback.

Shared example assets live under [`assets/`](./assets/). They are committed directly so native and wasm examples can load the same logical paths without symlinks or build-time copy steps.
