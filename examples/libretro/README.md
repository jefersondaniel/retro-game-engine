# Libretro example packaging

The examples use their existing shared `Game` implementation as a libretro core.
This directory documents the frontend shell; it contains no alternate game
logic. See the documentation's **Create a libretro core** tutorial for a guided
introduction and **Libretro platform support** for lifecycle and ARM builds.

Run commands from the repository root:

```sh
CARGO_BUILD_JOBS=2 cargo build -p clear-color --features libretro --lib
touch preview.rge
flatpak run --filesystem="$PWD":ro org.libretro.RetroArch \
  -L "$PWD/target/debug/libclear_color.so" "$PWD/preview.rge"
```

For a non-Flatpak installation, use `retroarch -L <core> <marker>` instead.
Select a compatible OpenGL driver in the frontend. Desktop compatibility GL
2.1 and GLES2/GLES3 are supported context families; desktop core-profile GL is
not the engine baseline.

The empty `.rge` marker establishes its parent as the asset root. Repository
examples request `examples/assets/...`, so put the marker at the repository
root. Keep this local marker untracked; generated libraries, logs and captures
belong under ignored build output. A packaged game can ship its marker beside
its own asset directories. No-content launch uses the frontend system
directory's `retro-game-engine` subdirectory.

Replace `clear-color` and the corresponding library name to try
`palette-sprite`, `mesh-basics`, `text-hud` or `platform-scene`. Cargo replaces
hyphens with underscores in library filenames. Linux emits `.so`, macOS
`.dylib`, and Windows `.dll`.

Each game crate needs:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[features]
libretro = ["engine/libretro"]
```

Its shared `src/lib.rs` keeps `engine::run!(MyGame)`. Build with `--lib` and the
libretro feature, without enabling the native executable host. Configure input
through the frontend's RetroPad bindings, including keyboard bindings when
using a keyboard as a controller.

Runtime validation must identify the frontend, actual GL/GLES version and
surfaces exercised: visible rendering, input, audio and resets. A successful
ARM compile is source compatibility evidence; it is not an ARM hardware test.
The current host requires Rust std filesystem access and operating-system
threads; VFS-only and threadless frontends need additional host work.
