+++
title = "Create a libretro core"
weight = 6
template = "page.html"
+++

A libretro core is your game packaged as a shared library. RetroArch loads that
library and supplies the window, controllers and audio device. Your game still
implements `Game` and starts with `engine::run!(MyGame)`; the engine exports the
libretro entry points for you.

This walkthrough uses the repository's `clear-color` game first, then explains
how to package your own game. You need Rust, this checkout and RetroArch. Run
commands from the repository root.

## Build a first core

The example already has the required library and feature configuration:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[features]
libretro = ["engine/libretro"]
```

`cdylib` produces the library a frontend can load. `rlib` also lets a native
launcher reuse the game crate. The local `libretro` feature forwards to the
engine and selects libretro exports from the existing `engine::run!` call.
Build only that library:

```sh
CARGO_BUILD_JOBS=2 cargo build -p clear-color --features libretro --lib
```

On Linux the result is `target/debug/libclear_color.so`. macOS uses `.dylib`;
Windows uses `.dll`. The core and frontend must have matching architecture and
operating-system ABI.

## Give the core an asset root

The engine accepts an `.rge` marker file. Its contents are ignored; its parent
directory becomes the root for asset requests. Create an empty marker at the
repository root so paths such as `examples/assets/...` resolve correctly:

```sh
touch preview.rge
```

Keep this local marker out of your commits. Do not put it inside `target/` for
these examples: that would make `target/` the asset root. For a distributed
game, put its marker alongside the directories referenced by game asset paths.

## Open it in RetroArch

For a native RetroArch installation:

```sh
retroarch -L "$PWD/target/debug/libclear_color.so" "$PWD/preview.rge"
```

For the Flatpak installation on Linux, expose the checkout for this launch:

```sh
flatpak run --filesystem="$PWD":ro org.libretro.RetroArch \
  -L "$PWD/target/debug/libclear_color.so" "$PWD/preview.rge"
```

Choose a compatible OpenGL video driver in RetroArch if your current driver
cannot load the core. The engine supports desktop OpenGL 2.1 compatibility and
OpenGL ES 2/3 contexts. A desktop core-profile context is not supported. Driver
names vary by frontend build; the negotiated context and its live version are
more useful than the driver's name when diagnosing startup.

The example clears the screen to dark blue. RetroArch owns the surrounding
window and scaling. If loading fails, run with RetroArch's `--verbose` option
and inspect the engine's frontend log messages.

## Try content and controls

Build another shared example with the same command shape:

```sh
CARGO_BUILD_JOBS=2 cargo build -p palette-sprite --features libretro --lib
```

Load `target/debug/libpalette_sprite.so` with the same marker. Explore
`mesh-basics`, `text-hud` and `platform-scene` for textured geometry, fonts and
audio. These use the same game sources as the other hosts; their asset requests
stay relative to the marker's parent.

Configure controllers through RetroArch's RetroPad mappings. A keyboard can
control a RetroPad through frontend bindings. Direct engine keyboard bindings
are not the libretro input path. See the [input mapping table](/advanced/libretro/#input-and-audio)
for button positions and available controls.

## Package your own game

Follow [Quick Start](/quick-start/) to create the shared `Game` implementation.
Keep it in `src/lib.rs`, including `engine::run!(MyGame)`. Add the `cdylib` crate
type and forwarding `libretro` feature shown above to its `Cargo.toml`, retaining
your existing engine dependency. Then run:

```sh
CARGO_BUILD_JOBS=2 cargo build --release --features libretro --lib
```

Ship the resulting shared library for the intended frontend architecture, your
`.rge` marker and the assets it references. Do not copy generated binaries into
shared example source directories. No handwritten `retro_*` functions or
separate libretro gameplay implementation are required.

Continue with [Libretro platform support](/advanced/libretro/) for lifecycle,
asset loading, OpenGL compatibility and ARM builds.
