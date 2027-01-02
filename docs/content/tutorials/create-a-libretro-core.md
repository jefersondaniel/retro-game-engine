+++
title = "Open your game in RetroArch"
weight = 100
template = "page.html"
+++

Open the [Quick Start](@/quick-start/_index.md) game in
[RetroArch](https://www.retroarch.com). RetroArch is the **frontend**.
It owns the window, maps the controls and plays sound. Your game becomes
a **core**, a library that talks to the frontend through libretro. A
separate file tells the core where to find the art.

| Evidence | What was checked |
|---|---|
| Compiled | The Quick Start game as a Linux core. |
| Run on hardware | Earlier games drew in RetroArch on Cortex-A53 with Mali-450. |
| Feature observed | On a virtual Linux display, RetroArch 1.22.2 (Flatpak) loaded the [timed lesson](@/tutorials/finish-the-game.md) with `-L` and the packaged marker. The window showed the game's title and opening menu. |
| Untested | Keys sent to that window did not register, so the trial stopped before gameplay, Restart or Core Options. |

Start with Rust, the finished Quick Start folder and a desktop RetroArch
installation that can load a local library. Run commands in `my-game`.
Use a frontend built for the same operating system and CPU as your Rust
tools. For a different machine or a 32-bit frontend on a 64-bit system,
[choose a target first](@/advanced/libretro-targets.md).

Keep `src/lib.rs` as it is. Its `engine::run!(Course)` line provides the
entry points. Cargo skips the desktop launcher when you pass `--lib`.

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
even though both filenames end in `.so`. If you set `CARGO_TARGET_DIR`,
use that directory in place of `target` throughout.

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

In PowerShell, `New-Item -ItemType File my-game.rge` makes the same empty file.

Check the lower-case extension. A text editor may add a hidden `.txt`.
Keep the marker outside `assets`. Inside it, the game would look for
`assets/assets/characters/beige_idle.png`.

```text
my-game/
├── Cargo.toml
├── src/
├── my-game.rge
├── assets/
│   └── characters/
│       └── beige_idle.png
└── target/
    └── debug/
        └── libmy_game.so
```

Only one image is shown. Keep the whole pack. In each command below,
`-L` selects the library and the last argument selects the marker.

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

For OpenGL, choose Settings > Drivers > Video > `gl` and restart
RetroArch. The default **Renderer** option also lets the core draw on
the CPU if the frontend rejects all its OpenGL requests.

With the Quick Start file, look for the character standing still near
the left edge of a blue picture. In the movement lesson you can walk
with the RetroPad's direction buttons.

RetroArch owns the surrounding window and scaling. If loading fails,
run RetroArch with
`--verbose`; the engine's messages appear in its log. To open the game from
RetroArch's own menus instead of the command line, see
[Loading the game from the frontend's menu](@/advanced/libretro.md#loading-the-game-from-the-frontend-s-menu).

## Controls

The Quick Start character stands still even with a working controller.
To test input, use [the movement lesson](@/tutorials/move-a-sprite.md).
Close the game, rebuild the library and run the same launch command.
Under Settings > Input find the keys or buttons assigned to port 1's
left and right directions. Hold one, release it and try the other.

The character should walk in the corresponding direction. RetroArch
turns those presses into a virtual controller called the **RetroPad**.
Changing the game's keyboard bindings won't change this test. Check the
[button positions](@/advanced/libretro.md#input-and-audio) if a face
button does something unexpected.

## Share your game

Build with optimizations. On Linux, make a fresh folder called `play`
with just the files the player needs.

```sh
cargo build --release --features libretro --lib
mkdir play
cp target/release/libmy_game.so my-game.rge play/
cp -R assets play/
(cd play && retroarch --verbose -L "$PWD/libmy_game.so" "$PWD/my-game.rge")
```

On macOS or Windows, copy the release `.dylib` or `.dll` instead and
adapt the launch command above to the files in `play`. With Flatpak,
give it access to the new folder too.

Move the folder away from the source and open the copy again. Check the
character as well as the background. A clear screen alone doesn't prove
the image came along. Include any other files the game loads at the same
paths relative to the marker. Ask players to extract the folder before
opening it. The core needs ordinary files it can read directly.

Label the download with the target system and CPU. For a game with
progress, test a save before sharing. Continue with
[Configure and troubleshoot a core](@/advanced/libretro.md) for a
restart and save test, or [build for another device](@/advanced/libretro-targets.md).
