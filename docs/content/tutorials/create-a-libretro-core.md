+++
title = "Make a libretro core"
weight = 100
template = "page.html"
+++

[RetroArch](https://www.retroarch.com) is a popular program for playing
games and emulators. It runs on PCs, Android, game consoles, and handheld
gaming devices, and gives every game the same controller setup, video
filters, and menus. Games plug into it as **cores**: libraries written to a
shared interface called libretro. You can use the same game code on
different devices. Each needs a core built for its operating system and
CPU, a compatible frontend, and support for the threads the engine uses.

The engine builds your game as a core with no changes to your code: the same
`Game` and the same `engine::run!(Course)` line export what RetroArch needs.

In this tutorial you build the `my-game` folder from the
[Quick Start](@/quick-start/_index.md) as a core and open it in RetroArch. You
need RetroArch installed. Run the commands in your game's folder.

## Build the core

The Quick Start's `Cargo.toml` already has what a core needs:

```toml
[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]
```

`cdylib` builds the game as a library RetroArch can load. The `libretro`
feature tells the engine to give that library the functions RetroArch calls;
your `engine::run!` line does the rest. Build it with that feature only, not
together with `native`:

```sh
cargo build --features libretro --lib
```

On Linux the result is `target/debug/libmy_game.so`; macOS makes
`target/debug/libmy_game.dylib` and Windows `target\debug\my_game.dll`.
Build on (or for) the same kind of machine RetroArch runs on: a core built
for a 64-bit Linux PC does not load on an ARM handheld
([Building for ARM handhelds](@/advanced/libretro.md#building-for-arm-handhelds)).

## Give the core a content file

RetroArch starts a core by opening a file with it, the way an emulator opens
a game cartridge. For engine games that file is an `.rge` file. Its contents
do not matter (it can be empty); what matters is where it is: the engine
reads your game's files from the folder that contains it. Your game loads
paths such as `assets/characters/beige_idle.png` from its own folder, so put
the `.rge` file there, next to `Cargo.toml` and `assets/`:

```sh
touch my-game.rge
```

In PowerShell, `New-Item my-game.rge` makes the same empty file.

## Open it in RetroArch

For a native RetroArch installation on Linux:

```sh
retroarch -L "$PWD/target/debug/libmy_game.so" "$PWD/my-game.rge"
```

For the Flatpak installation on Linux, let RetroArch see the game's folder
for this launch:

```sh
flatpak run --filesystem="$PWD":ro org.libretro.RetroArch \
  -L "$PWD/target/debug/libmy_game.so" "$PWD/my-game.rge"
```

On macOS, with RetroArch in Applications:

```sh
/Applications/RetroArch.app/Contents/MacOS/RetroArch -L "$PWD/target/debug/libmy_game.dylib" "$PWD/my-game.rge"
```

On Windows, from PowerShell in the game's folder (with RetroArch's folder on the `PATH`, or the full path to
`retroarch.exe`):

```powershell
retroarch.exe -L "$PWD\target\debug\my_game.dll" "$PWD\my-game.rge"
```

The engine draws with OpenGL. If RetroArch cannot start the core, set its
video driver to `gl` (Settings > Drivers > Video) and try again.

With the Quick Start file, look for the character standing still near
the left edge of a blue picture. In the movement lesson you can walk
with the RetroPad's direction buttons.

RetroArch owns the surrounding window and scaling. If loading fails,
run RetroArch with
`--verbose`; the engine's messages appear in its log. To open the game from
RetroArch's own menus instead of the command line, see
[Loading the game from the frontend's menu](@/advanced/libretro.md#loading-the-game-from-the-frontend-s-menu).

## Controls

In RetroArch, games see a standard controller, the RetroPad: the d-pad, four
face buttons, shoulders, Start, and Select. RetroArch maps the player's real
gamepad, or their keyboard, onto it. Your game's keyboard bindings are not
used there; the RetroPad drives your player buttons directly, so the
[tutorials](@/tutorials/_index.md)' character, which walks with player 1's
Left and Right buttons, walks with the RetroPad's d-pad. See the
[input mapping table](@/advanced/libretro.md#input-and-audio) for button
positions and available controls.

## Share your game

Build a release core, which runs faster:

```sh
cargo build --release --features libretro --lib
```

To share the game, give players three things: the core
(`target/release/libmy_game.so`, or `libmy_game.dylib` / `my_game.dll`), the
`.rge` file, and your `assets` folder next to that `.rge` file. They open the
`.rge` file with your core in RetroArch.

Continue with [Libretro](@/advanced/libretro.md) for lifecycle,
asset loading, OpenGL compatibility and ARM builds.
