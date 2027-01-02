+++
title = "Distribute a desktop game"
weight = 109
+++

Build a folder a player can unpack and run on Linux or macOS. You'll
test it first from inside the folder and then from somewhere
else. For an `.exe`, follow [the Windows steps](@/advanced/windows.md).

| What has been tried | Evidence |
| --- | --- |
| Linux | The extracted x86-64 release example ran on a virtual X display with the software renderer. Nobody checked sound by ear. |
| macOS | An earlier run on an M1 captured six pictures and checked that the audio callback ran. |
| Archive checked | After extraction, the Linux x86-64 release example and launcher were executable and the idle pose was present. |

## Start with one picture

Use the [Quick Start](@/quick-start/_index.md) through its desktop
launch. You'll need the same build tools, display and audio output.
Run commands in the folder containing `Cargo.toml`. Keep the terminal
open so you can read errors after the window closes.

The game asks for `assets/characters/beige_idle.png`. That single file
makes a useful test. A blue background alone doesn't count as success.
Look for [the character on the left](@/quick-start/_index.md) too.

## Give the window an icon

This step is optional. Use a square PNG. The pack has a 128 × 128
front view that differs from the idle pose so you can
tell which file loaded. In `src/lib.rs`, add this line just below the imports.

<!-- BEGIN COMPILED: icon-bytes -->

```rust
const ICON: &[u8] = include_bytes!("../assets/characters/beige_front.png");
```
<!-- END COMPILED: icon-bytes -->

The path starts at the source file, so `..` goes up from `src` to the
project folder. Replace `Course`'s `config` method with this one.

<!-- BEGIN COMPILED: desktop-icon -->

```rust
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            icon: Some(WindowIcon::png(ICON)),
            ..GameConfig::default()
        }
    }
```
<!-- END COMPILED: desktop-icon -->

Rust puts the front view into the program when you build it. Change
that PNG and you need to rebuild. The idle pose still comes from disk
when you play. You can leave the front view out of the player folder
if nothing else loads it.

On X11 the engine supplies the picture to the window manager, which
decides where to show it. On Wayland supply an icon through a desktop
entry. On macOS the app bundle supplies the icon. This loose executable
doesn't create either kind of package.

A missing source file stops compilation on every platform. On X11 and
Windows a damaged or non-square PNG causes a warning at startup. The window
can still open without the icon.

## Make a clean copy

Build on the operating system and for the processor you want to support.
Keep separate archives for each. These commands assume Cargo's default
output folder and the Quick Start package name.

```sh
cargo build --release --features native --bin my-game
stage=$(mktemp -d)
mkdir -p "$stage/My Game/assets/characters"
cp target/release/my-game "$stage/My Game/"
cp assets/characters/beige_idle.png "$stage/My Game/assets/characters/"
cd "$stage"
unset RGE_CONTENT_DIR
```

Using a fresh folder outside the project keeps yesterday's files out
of the test. The space in the name also tests your quoting. If you set
`CARGO_TARGET_DIR`, take the program from its `release` folder instead.

```text
My Game/
├── my-game
└── assets/
    └── characters/
        └── beige_idle.png
```

For a later lesson, copy the whole `assets` tree instead of just the
idle pose. Include files opened only after a menu choice or level
change, and any required credits and licenses. The player doesn't
need Cargo, your sources or the rest of the build folder.

## Change the working directory

Run each line separately from the temporary folder. Close the game
between attempts. Parentheses keep the first change of folder local
to that command.

```sh
(cd "My Game" && ./my-game)
"./My Game/my-game"
"./My Game/my-game" --content "My Game"
```

1. Look for the character. The working directory contains `assets`.
2. Look for a load error naming the idle pose and the working directory.
   The program is the same, but now it looks for `assets` one level
   too high. If the picture loads, check for another copy in that folder.
3. Look for the character again. The flag points to the folder
   **containing** `assets`. Passing `My Game/assets` would make the
   game look for `assets/assets/characters/beige_idle.png`.

The host takes the first available setting in each row. A missing file
doesn't make it try the next setting.

| Path in the game | Flag | Environment variable | Default folder |
| --- | --- | --- | --- |
| `assets/…` | `--content` | `RGE_CONTENT_DIR` | Working directory |
| `app://…` | `--app-dir` | `RGE_APP_DIR` | Beside the executable |
| `user://…` | `--user-content` | `RGE_USER_CONTENT` | `user-content` under the working directory |

For example, `app://manual.txt` goes beside `my-game` by default.
Changing `--content` leaves that lookup alone. Keep player additions
separate from the files you replace on an update. The default
[save store](@/concepts/saving-data.md) uses the player's system data
folder and the game's storage ID.

### What happened on Linux

From inside the folder, the window titled `Collect the coins` showed
the character on blue. From the parent folder the game exited with
code 1. The error named `assets/characters/beige_idle.png`, explained
that neither `--content` nor `RGE_CONTENT_DIR` was set and suggested
running from the game's folder or passing `--content <dir>`.
Both `--content "My Game"` and the launcher below brought the
character back from the parent folder.

The X window carried a 128 × 128 icon in its `_NET_WM_ICON` property.
There was no window manager to draw it.

## Give players a launch command

For a movable folder, save this as `start.sh` beside `my-game`.
It uses the script's location even when the terminal starts elsewhere.

```sh
#!/bin/sh
cd "$(dirname "$0")" || exit 1
exec ./my-game --content .
```

From the temporary folder, set the permissions, try the launcher,
then pack the folder.

```sh
chmod +x "My Game/start.sh" "My Game/my-game"
"./My Game/start.sh"
tar -czf my-game.tar.gz "My Game"
```

Give the player the archive and instructions to extract it, open a
terminal in `My Game` and run `./start.sh`. Test an extracted copy on
a second system without your development tools. On Linux, run
`ldd ./my-game` on your own build there and check for missing libraries.
On macOS, check the processor with `file ./my-game`. A terminal launch
doesn't test a signed, notarized app opened from the desktop.

If no window opens, read the first startup error. Check execute
permissions, system libraries, display and audio output before moving
pictures around. For a graphics problem, compare with
`RGE_RENDERER=software ./start.sh` and read the
[CPU renderer limits](@/advanced/cpu-renderer.md).
