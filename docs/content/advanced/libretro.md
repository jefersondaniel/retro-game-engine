+++
title = "Libretro platform support"
weight = 120
+++

Libretro separates a game core from the frontend that presents it. A frontend
such as RetroArch loads your shared library, calls it once per video frame and
routes controller input, video and audio. The engine's libretro host adapts
those callbacks to the same `Game` contract used on other platforms.

Start with [Create a libretro core](/tutorials/create-a-libretro-core/) for a
buildable example. This page explains the platform policies you need when
packaging a game or diagnosing a frontend integration.

## Packaging and content roots

Build your game library with a local `libretro` Cargo feature forwarding to
`engine/libretro` and `crate-type = ["cdylib", "rlib"]`. The existing
`engine::run!(MyGame)` invocation supplies the C ABI exports. Enable libretro on
the library build; do not also enable the native executable host.

| Launch mode | Asset root |
|---|---|
| Load an `.rge` marker | The marker's parent directory |
| Start without content | `retro-game-engine` inside the frontend's system directory |

The marker may be empty. Game code continues to request normalized virtual
paths through `Assets`; it never opens the marker or accesses frontend APIs.
For example, `assets.load_image("images/player.png")` resolves beneath the
selected root. A no-content launch therefore needs the same assets installed
under the frontend's system directory. Prefer a marker when distributing a
self-contained game folder.

This host reads files through Rust's standard filesystem APIs. A frontend's
permission to access a path does not automatically grant that access to a
sandboxed core process. Flatpak launches must expose the library and asset
folder. Frontends that require all file access through libretro VFS need a
future transport implementation.

Loads are pumped between game frames. A bounded number of requests is handled
per pass, but one large image or custom decode can still delay a frame. Keep
startup content modest and use asset readiness to show loading progress;
`Game::frame` should never perform its own file reads or parsing.

## Released frontend integration

The libretro host uses `libretro-core` 1.0 from crates.io. Its
`Runtime::create_glow_context()` loads standard glow during frontend context reset,
including supported extension aliases. Native and shared rendering code continue
to depend on glow directly and do not acquire a libretro dependency.

Engine-requested graphics resets and frontend soft resets reuse the existing glow
context while rebuilding GPU resources. Actual context loss abandons old names;
the next frontend reset loads a fresh context. Game code uses the same `Game`
callbacks throughout and does not need to call glow or libretro APIs.

## Graphics compatibility

| Frontend context | Engine rendering path |
|---|---|
| Desktop OpenGL 2.1 compatibility or newer compatibility context | GLSL 1.20 baseline |
| OpenGL ES 2.0 | GLSL ES 1.00 baseline |
| OpenGL ES 3.x | GLES2-compatible rendering with GLSL ES 1.00 |
| Desktop OpenGL core profile | Unsupported |
| Vulkan or Direct3D | Unsupported |

The renderer does not require instancing, vertex array objects, texture arrays
or 32-bit element indices. It queries live context capabilities rather than
assuming that the requested context name proves support. This matters on older
frontends whose context negotiation differs from their actual GL driver.

The core submits its logical viewport dimensions. RetroArch applies final
window scaling and aspect policy; the core does not draw frontend letterbox
bars into the submitted image. A logical viewport change updates the core's
reported geometry within the host's validated maximum.

## Lifecycle and resets

A frontend can recreate graphics without restarting gameplay. The engine keeps
CPU renderer resources and game state, rebuilds GPU objects and calls
`Game::on_graphics_reset` for any additional game-owned reassertion. Ordinary
sprites, textures and fonts do not need manual recreation.

RetroArch's soft reset is different: it reconstructs the game session, after
writing pending `ctx.storage` changes so the new session loads them. Saved data
lives in the frontend save directory, or next to the content when the frontend
has none. Save states, rewind, runahead and rollback are not supplied by the engine's `Game`
contract. Do not assume frontend menu availability means a game implements
those features.

Workers started through `ctx.workers` are operating-system threads. Unloading
the game or a soft reset waits for each worker to finish its current message,
because the frontend may unload the core's code next; keep `Worker::receive`
and `Job::run` bounded.

The engine keeps game state on its owning thread. Stateful callbacks on a
different thread are rejected with diagnostics; the host does not move
`Renderer`, `Audio` or your game between threads. Graphics cleanup is performed
only when a valid context is available.

## Input and audio

RetroPad input maps to the engine's portable controller positions:

| RetroPad | Engine control |
|---|---|
| D-pad | Directional input |
| B / A / Y / X | PlayerButton A / B / X / Y (South / East / West / North) |
| L / R | PlayerButton C / Z (left / right shoulder) |
| Select / Start | Select / Start |
| Left analog stick | Directional input through the shared 0.35 deadzone |

Ports retain their player positions. Unavailable declared players remain empty
rather than shifting another controller into their slot. Pointer input is
available when the frontend supplies it. Keyboard-to-RetroPad bindings belong
to the frontend; raw keyboard callbacks and haptics are outside this host's
current scope.

The core advertises 60 video frames per second. The software mixer uses the
game's configured sample rate, handles mono or stereo game output, and submits
stereo signed 16-bit samples to the frontend. Fractional sample counts are
carried between frames. Silence is submitted when nothing plays so frontend
audio timing continues to advance.

Resident WAV/OGG and streamed MP3 use the shared software audio backend. Stream
decoding uses operating-system threads; libretro portability does not make this
implementation suitable for threadless or bare-metal targets.

## Building for ARM

A libretro core must match its frontend's CPU architecture, operating system and
ABI. Rust target installation enables compilation; producing a loadable shared
library also requires that target's linker and system libraries.

These commands check source compatibility with common Linux ARM targets:

```sh
rustup target add armv7-unknown-linux-gnueabihf aarch64-unknown-linux-gnu
CARGO_BUILD_JOBS=2 cargo check -p clear-color --features libretro --lib \
  --target armv7-unknown-linux-gnueabihf
CARGO_BUILD_JOBS=2 cargo check -p clear-color --features libretro --lib \
  --target aarch64-unknown-linux-gnu
```

With an AArch64 Linux GNU cross toolchain installed, build the artifact with:

```sh
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
CARGO_BUILD_JOBS=2 cargo build -p clear-color --release --features libretro --lib \
  --target aarch64-unknown-linux-gnu
```

The library is then under `target/aarch64-unknown-linux-gnu/release/`.
ARMv7 similarly needs a compatible hard-float GNU toolchain and linker setting.
These are Linux target examples, not Android or console binaries.

Compilation alone does not verify rendering, input or audio on an ARM device.
Validate the resulting core in its actual frontend and record the live GL
version. A GLES2/GLES3 test context on a desktop machine checks graphics API
behavior separately from physical ARM-device compatibility.

## Diagnosing startup

- Confirm that frontend and core architecture match before debugging gameplay.
- Check the frontend log for rejected context requests or unsupported live GL
  versions; select a compatible GL driver when available.
- For missing assets, inspect marker placement and process filesystem access.
- For missing controls, configure the frontend's RetroPad port and bindings.
- For game or GPU errors, inspect the engine's frontend log/message before
  treating a black frame as successful loading.

See [Host Integration](/advanced/host-integration/) for the responsibilities of
a custom host and [Portability Guidance](/advanced/portability/) for shared-game
rules.
