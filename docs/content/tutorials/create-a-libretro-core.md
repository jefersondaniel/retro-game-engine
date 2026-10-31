+++
title = "Make a libretro core"
weight = 6
template = "page.html"
+++

[RetroArch](https://www.retroarch.com) is a popular program for playing
games and emulators. It runs on PCs, Android, game consoles, and handheld
gaming devices, and gives every game the same controller setup, video
filters, and menus. Games plug into it as **cores**: libraries written to a
shared interface called libretro. Shipping your game as a core puts it on
every device RetroArch runs on, without a separate port for each.

The engine builds your game as a core with no changes to your code: the same
`Game` and the same `engine::run!(MyGame)` line export what RetroArch needs.

In this tutorial you build an example as a core and open it in RetroArch,
then do the same for your own game. You need RetroArch installed. Run the
commands from the repository root.

## Build a first core

The example already has the required library and feature configuration:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[features]
libretro = ["engine/libretro"]
```

`cdylib` builds the game as a library RetroArch can load. The `libretro`
feature tells the engine to give that library the functions RetroArch calls;
your `engine::run!` line does the rest. Build it:

```sh
cargo build -p clear-color --features libretro --lib
```

On Linux the result is `target/debug/libclear_color.so`; macOS makes a
`.dylib` and Windows a `.dll`. Build on (or for) the same kind of machine
RetroArch runs on: a core built for a 64-bit Linux PC does not load on an ARM
handheld.

## Give the core a content file

RetroArch starts a core by opening a file with it, the way an emulator opens
a game cartridge. For engine games that file is an `.rge` file. Its contents
do not matter (it can be empty); what matters is where it is: the engine
reads your game's pictures and sounds from the folder that contains it.

The examples load files such as `examples/assets/...`, starting from the
repository root, so put the `.rge` file there:

```sh
touch preview.rge
```

Do not commit this file; it is only for trying cores locally. For a game you
ship, put the `.rge` file next to your game's asset folders.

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

The engine draws with OpenGL. If RetroArch cannot start the core, set its
video driver to `gl` (Settings > Drivers > Video) and try again.

The example clears the screen to dark blue. RetroArch owns the surrounding
window and scaling. If loading fails, run RetroArch with `--verbose`; the
engine's messages appear in its log.

## Try content and controls

Build another shared example with the same command shape:

```sh
cargo build -p palette-sprite --features libretro --lib
```

Load `target/debug/libpalette_sprite.so` with the same `.rge` file. The
`text-hud` and `platform-scene` examples add text and sound.

In RetroArch, games see a standard controller, the RetroPad: the d-pad, four
face buttons, shoulders, Start, and Select. RetroArch maps the player's real
gamepad, or their keyboard, onto it. Your game's keyboard bindings are not
used there; the RetroPad drives your player buttons directly. See the [input mapping table](/advanced/libretro/#input-and-audio)
for button positions and available controls.

## Package your own game

Your `my-game` crate from the [Quick Start](/quick-start/) already has the
`cdylib` crate type. Add the `libretro` feature next to `native` in
`my-game/Cargo.toml`:

```toml
[features]
default = []
native = ["engine/native"]
libretro = ["engine/libretro"]
```

Build a release core:

```sh
cargo build --release -p my-game --features libretro --lib
```

To share the game, give players three things: the core
(`target/release/libmy_game.so`, or `.dll` / `.dylib`), an `.rge` file, and
your asset folder next to that `.rge` file. They open the `.rge` file with
your core in RetroArch.

Continue with [Libretro platform support](/advanced/libretro/) for lifecycle,
asset loading, OpenGL compatibility and ARM builds.
