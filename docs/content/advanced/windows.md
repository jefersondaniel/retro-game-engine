+++
title = "Windows support"
weight = 110
+++

On Windows, your game is the same native desktop program as on Linux and
macOS: a window with an OpenGL 2.1 context, WASAPI audio through `cpal`, and
`gilrs` controllers. The game crate, `Game` implementation, and
`engine::run!(MyGame)` line do not change.

## Build on Windows

Install Rust with the default MSVC toolchain (`rustup` asks for the Visual
Studio Build Tools), then run from the workspace root:

```bash
cargo run -p clear-color --features native
```

Asset paths resolve from the working directory, as on other desktops. Started
from Explorer, a game's working directory is the folder of its `.exe`, so ship
the asset directories next to it.

## Build for Windows from Linux or macOS

[`cargo-xwin`](https://github.com/rust-cross/cargo-xwin) cross-compiles for
the MSVC target with `clang-cl` and `lld-link`. On first use it downloads the
Microsoft C runtime and Windows SDK, which accepts Microsoft's license for
them.

```bash
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
cargo xwin build --target x86_64-pc-windows-msvc -p my-game --features native --bin my-game
```

The program is `target/x86_64-pc-windows-msvc/debug/my-game.exe`. Pass
`--bin` so that a crate that is also a `cdylib` (for web and Android) does not
build both: on MSVC the library and the program would write the same `.pdb`
debug file, and Cargo warns about the collision.

## Run under Wine

With [Wine](https://www.winehq.org/) installed, `cargo xwin run` starts the
Windows build in it. Run from the workspace root so asset paths resolve:

```bash
cargo xwin run --target x86_64-pc-windows-msvc -p platform-scene --features native --bin platform-scene
```

Wine forwards OpenGL to the host driver and audio to PulseAudio or PipeWire,
so this checks the Windows build's rendering and audio end to end. It does not
replace a run on real Windows: GPU drivers there differ.

The native smoke script runs its whole suite (unit-test filters, frame
captures, and a real audio callback) against the Windows build when you name
the target. It uses a separate Wine prefix under `target/wine-prefix`:

```bash
NATIVE_DESKTOP_SMOKE_TARGET=x86_64-pc-windows-msvc scripts/smoke_native_desktop.sh
```

## Release builds without a console window

A Rust program opens a console window next to the game window unless it uses
the Windows GUI subsystem. Add this line at the top of your game's `main.rs`
to drop the console from release builds and keep it in debug builds, where
it shows host reports and panic messages:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

engine::run!(MyGame);
```

Without a console, startup errors and host reports are not shown anywhere,
so test release builds before you ship them.

## Saved data

`ctx.storage` saves under `%APPDATA%\<storage id>\`. See
[Saving data](/concepts/saving-data/).

## Libretro cores

Build a Windows core the same way, with the `libretro` feature:

```bash
cargo xwin build --target x86_64-pc-windows-msvc -p my-game --features libretro --lib
```

RetroArch loads `my_game.dll`. See [Libretro platform support](/advanced/libretro/).
