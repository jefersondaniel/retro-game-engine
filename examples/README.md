# Examples

Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.

This README is maintained manually until a future docs generator reads `package.metadata.example` from each example crate.

## Basics

Example | Description | Web | Native
--- | --- | --- | ---
[`bouncing-sprite`](./bouncing-sprite) | Loads shared Kenney sprite and audio assets for an interactive bounce demo. | Yes | Yes
[`bitmap-font-mugen`](./bitmap-font-mugen) | Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader. | Yes | Yes
[`blend-clip`](./blend-clip) | Demonstrates blend modes, clipping, and per-item color transforms. | Yes | Yes
[`clear-color`](./clear-color) | Clears the output to a fixed color. | Yes | Yes
[`custom-loader-atlas`](./custom-loader-atlas) | Loads Kenney TextureAtlas XML through an example-owned custom loader. | Yes | Yes
[`logical-viewport`](./logical-viewport) | Demonstrates runtime logical viewport changes, projection, and pointer mapping. | Yes | Yes
[`mesh-basics`](./mesh-basics) | Draws textured meshes from image, atlas-region, and palette-variant sources. | Yes | Yes
[`palette-sprite`](./palette-sprite) | Draws a sprite from in-memory indexed pixels with swappable palettes. | Yes | Yes
[`platform-scene`](./platform-scene) | Shows layers, resident and streamed audio controls, and a fixed HUD. | Yes | Yes
[`sprite-animation`](./sprite-animation) | Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet. | Yes | Yes
[`text-hud`](./text-hud) | Renders and updates HUD text from a Kenney TTF font. | Yes | Yes

Native examples run through an explicit Cargo feature. Each native launcher is a
thin wrapper that calls the same public `engine::run!(ExampleGame)` macro as the
library-style targets:

```bash
cargo run -p clear-color --features native
```

Native audio-bearing examples use the desktop OS audio device. If no compatible
default output device is available, native startup reports that as a host error
rather than falling back to silent playback.

Native controller input uses the same portable player-button mapping as browser
standard gamepads for desktop devices exposed through `gilrs`: dpad/left stick
drive directions, South/East drive `A`/`B`, shoulders drive `C`/`Z`, and
Start/Select remain player-owned controls. Runtime rebinding, haptics, and
device-specific profiles remain future work.

For native audio demos, run `platform-scene` from the workspace root and use
Left/Right or Space to start streamed MP3 playback, Space to jump and play the
OGG SFX, move into the gem to play the WAV SFX and resident OGG loop fixture,
and press P to pause/resume long-running audio:

```bash
cargo run -p platform-scene --features native
```

`bouncing-sprite` also plays its OGG jump SFX when the sprite bounces:

```bash
cargo run -p bouncing-sprite --features native
```

## Native Maintainer Smoke

```bash
./scripts/smoke_native_desktop.sh
```

The script checks every example marked `native = true` with its desktop launch
feature, runs deterministic native checks for input, filesystem loading
diagnostics, lifecycle and host effects, proves generated PCM reaches the
deterministic fake output callback bridge, checks native WAV/OGG/MP3 fixture
routes independently through fake output, drives the shared `platform-scene`
controls until example-level audio reaches native fake output, runs the private
clear-color, textured, and retained-renderer feature native visual captures,
runs representative shared example captures for `clear-color`, `mesh-basics`,
and the audio-bearing `platform-scene`, then runs the real-device native audio
callback smoke. The retained-renderer feature capture draws sprites, atlas
regions, palette variants, meshes, blend modes, clips, and bitmap-font text
through the same native runtime. The shared example captures import the actual
example `Game` types instead of copying game logic. It is strict by default:
example launchers and deterministic native checks must pass,
visual capture must launch a real desktop runtime, and audio must reach the real
output callback. Visual capture uses `xvfb-run -a` automatically when `xvfb-run` is
installed; set `NATIVE_DESKTOP_SMOKE_USE_XVFB=0` to force the current desktop
session, or `NATIVE_DESKTOP_SMOKE_USE_XVFB=1` to require Xvfb and fail early if
it is missing. For diagnostic passes that should record unavailable
display/audio surfaces without claiming production proof, set
`NATIVE_DESKTOP_SMOKE_ALLOW_UNAVAILABLE=1`. Each run writes a tab-separated
verification report to
`/tmp/retro-game-engine-native-smoke-logs/native_desktop_smoke_report.tsv` by
default; set `NATIVE_DESKTOP_SMOKE_REPORT=/path/to/report.tsv` to override it.

The visual smoke fixtures use a private smoke-only silent audio backend so
renderer verification can run on virtual-display machines without an audio
device. That is not a production fallback; real desktop audio is verified only by
the separate audio callback smoke. On a machine with usable audio output, that
audio smoke installs and starts generated PCM, resident WAV, encoded OGG, and
streamed MP3 fixture routes before accepting callback output as passing.

The individual private executables remain useful when narrowing a failure:

```bash
NATIVE_SMOKE_CAPTURE=/tmp/retro-game-engine-native-smoke.ppm cargo run -p engine-native --features smoke --example clear_color_smoke
NATIVE_TEXTURED_SMOKE_CAPTURE=/tmp/retro-game-engine-native-textured-smoke.ppm cargo run -p engine-native --features smoke --example textured_smoke
NATIVE_VISUAL_FEATURE_SMOKE_CAPTURE=/tmp/retro-game-engine-native-visual-feature-smoke.ppm cargo run -p engine-native --features smoke --example visual_feature_smoke
NATIVE_SHARED_CLEAR_COLOR_SMOKE_CAPTURE=/tmp/retro-game-engine-native-shared-clear-color-smoke.ppm cargo run -p engine-native --features smoke --example shared_clear_color_smoke
NATIVE_SHARED_MESH_BASICS_SMOKE_CAPTURE=/tmp/retro-game-engine-native-shared-mesh-basics-smoke.ppm cargo run -p engine-native --features smoke --example shared_mesh_basics_smoke
NATIVE_SHARED_PLATFORM_SCENE_SMOKE_CAPTURE=/tmp/retro-game-engine-native-shared-platform-scene-smoke.ppm cargo run -p engine-native --features smoke --example shared_platform_scene_smoke
cargo run -p engine-native --features smoke --example audio_smoke
```

For a broader production-readiness pass that also runs workspace tests, wasm
checks, libretro compile and dependency-isolation checks, source inspections for
host-runner routing, desktop dependency containment, native real-audio path
isolation, and native example wrapper neutrality, and a mobile target check when
an Android or iOS Rust target is installed, use:

```bash
./scripts/verify_production_desktop.sh
```

This wrapper is also strict by default. It records unavailable real display,
audio, or mobile toolchain surfaces separately from failures, writes a
tab-separated report to
`/tmp/retro-game-engine-production-desktop-logs/production_desktop_report.tsv`,
and exits non-zero unless every required surface is proven. For headless
diagnostic runs that should keep the report while acknowledging missing hardware
or targets, set `PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE=1`.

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

In the `bouncing-sprite` wasm build, click/focus the canvas to unlock input and audio, then use arrows to steer, Space to toggle speed, and pointer press/drag to target the sprite. In the native build, no browser unlock is needed. The jump SFX plays when the sprite bounces off an edge after audio is available.

In the `platform-scene` wasm build, click/focus the canvas and use Left/Right arrows to move the character, Space to jump, and P to pause/resume long-running audio. The native build uses the same controls without browser audio unlock. For browser gamepad smoke testing, P1 and P2 Left/Right/A/B controls are bound to the same actions so a pad exposed by the browser as slot 0 or slot 1 can move, jump, and toggle audio pause in this single-character demo. The first movement starts streamed MP3 background music after audio unlock on wasm or after the short in-game start delay on native; touching the gem plays the WAV SFX once and starts a resident OGG intro->loop fixture. The MP3 uses whole-file looping, not a loop region. Jumping plays the OGG SFX. The world layer scrolls with a game-owned `Transform2D`; the HUD stays fixed. Browser runtime diagnostics are reported to the developer console.

In the `logical-viewport` wasm build, resize the browser window or containing page area, press `V` to toggle the logical viewport mode, and move the pointer across the content and bars. The colored edge markers should stay inside the active logical viewport, while the HUD reports logical coordinates only over projected content and `outside logical viewport` over bars.

For a high-DPI/backing-store smoke, run the `logical-viewport` commands above on a high-DPI display or change browser zoom. The CSS/presentation canvas size should stay unchanged, but browser devtools may show a larger `canvas.width` / `canvas.height` drawing buffer after host limit and pixel-budget clamping. Pointer coordinates in the HUD remain logical; bars stay outside logical space; generated `examples/wasm/target/` files are build output and remain ignored.

For high-DPI text smoke, build `text-hud` the same way. TTF HUD text should stay the same logical size while rasterizing more sharply on high-DPI output, and the moving `TextSnap::Never` label should keep smooth fractional motion.

Wasm runtime diagnostics are console-first. If the shared shell is blank, check the browser developer console for missing `examples/wasm/target/wasm_example.js`, startup/frame errors, asset fetch/decode failures, WebAudio unlock messages, and `HostEffect::ReportError` output. Serve the workspace root so root-relative example asset paths resolve. Browser blur/hidden/pagehide releases held input; hidden/pagehide also resets the next frame `dt` to zero without adding a game-facing pause callback.

Shared example assets live under [`assets/`](./assets/). They are committed directly so native and wasm examples can load the same logical paths without symlinks or build-time copy steps.
