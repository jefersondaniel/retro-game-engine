+++
title = "Build and distribute on Windows"
weight = 110
+++

Make a zip with a Windows program and the files it needs. Test the
extracted copy from PowerShell before you hide the console or add a
shortcut. Start with the [Quick Start](@/quick-start/_index.md)
desktop game. It needs just one picture at runtime.

| Check | Evidence |
| --- | --- |
| Windows build | The x64 MSVC desktop example with a window icon cross-compiled in debug mode. Its executable imports `VCRUNTIME140.dll`. |
| Windows tests | Engine unit tests have passed on a Windows runner. |
| Wine on Linux | The x64 MSVC debug example ran under Wine 10.15 with the software renderer on a virtual X display. See the [Wine results](#try-it-under-wine). |
| Windows hardware | Launching this zip, Windows graphics drivers, icon placement and sound remain unverified. |

## Build on Windows

Install Rust with the MSVC toolchain and the C++ build tools offered
by the installer. Open a fresh PowerShell window in the folder with
`Cargo.toml`. Start with the ordinary console launcher so you can read
a startup error.

```powershell
cargo build --release --features native --bin my-game
```

Check that Cargo finished successfully before copying anything. An
older executable can survive a failed build. With the default output
folder the file is `target\release\my-game.exe`. If you set
`CARGO_TARGET_DIR`, use its `release` folder instead.

Use your package's binary name after `--bin`. This selects the
desktop program and avoids building a separate dynamic library with
the same debug information filename.

## Pack the folder

These PowerShell commands make a fresh folder and zip outside your
project. Keep this session open for the launch tests.

```powershell
$stage = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$game = Join-Path $stage 'My Game'
$pictures = Join-Path $game 'assets\characters'
New-Item -ItemType Directory -Path $pictures -Force
Copy-Item .\target\release\my-game.exe $game
Copy-Item .\assets\characters\beige_idle.png $pictures
Compress-Archive -Path $game -DestinationPath "$stage\game.zip"
Expand-Archive "$stage\game.zip" "$stage\check"
Set-Location "$stage\check"
```

Open the extracted `My Game` folder. Look for `my-game.exe` and
`assets\characters\beige_idle.png`. For a larger game replace the
picture copy with a copy of every required directory, including
sounds, fonts, levels and notices. Preserve the paths the game uses.
Don't ask players to run the program inside the zip viewer.

## Test the extracted copy

Clear any content override in this PowerShell session. Run one line
at a time, closing the game after each launch.

```powershell
Remove-Item Env:RGE_CONTENT_DIR -ErrorAction SilentlyContinue
Set-Location '.\My Game'
.\my-game.exe
Set-Location ..
& '.\My Game\my-game.exe'
& '.\My Game\my-game.exe' --content '.\My Game'
```

Look for the helmeted character on blue on the first and last
launches. On the middle one, look for a missing picture error naming
the working directory. The `&` runs the quoted program path. It
doesn't change the folder Windows gives the process.

For a shortcut, set **Target** to the full path of the extracted
`my-game.exe` and **Start in** to the folder containing `assets`.
Test the shortcut and a double-click separately. If only one works,
compare the starting folders. An explicit `--content` argument wins
over `RGE_CONTENT_DIR`, which wins over the working directory. See
[how each kind of path is resolved](@/advanced/desktop.md#change-the-working-directory).

Try the zip on a Windows computer without the build tools. If Windows
reports a missing `VCRUNTIME140.dll`, check that the supported Visual
C++ runtime for the program's architecture is installed. For an x64
build use the x64 redistributable. A missing runtime can prevent
Windows from starting the program at all.

If startup reaches the engine, check the console for audio and
display errors. From inside the extracted game folder try
`.\my-game.exe --renderer software` to compare the
[CPU renderer](@/advanced/cpu-renderer.md). Also try the default
renderer and record which one actually ran. The Quick Start is
silent. To test audio, use a build with a known sound and listen
for it.

## Build For Windows From Linux Or macOS

For an x64 MSVC build you can use `cargo-xwin` with `clang-cl` and
`lld-link`. Review the Microsoft runtime and Windows SDK license
terms before first use. The tool downloads those components and
accepts their terms.

```sh
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
cargo xwin build --release --target x86_64-pc-windows-msvc --features native --bin my-game
```

Take `my-game.exe` from
`target/x86_64-pc-windows-msvc/release/`. Copy it into the same
folder layout as above. Keep the Windows files separate from a
[Linux or macOS release](@/advanced/desktop.md).

## Try It Under Wine

From a folder containing only the unpacked `My Game` directory,
repeat the working directory check.

```sh
unset RGE_CONTENT_DIR
(cd "My Game" && wine ./my-game.exe)
wine "./My Game/my-game.exe"
wine "./My Game/my-game.exe" --content "My Game"
```

In Wine 10.15 the test used a fresh prefix with `mscoree` and
`mshtml` disabled. From inside the folder the window titled
`Collect the coins` showed the character on blue. From the parent
folder the program exited with code 1. The error named the missing
idle picture, showed paths on the `Z:\` drive and explained that the
working directory was used because neither `--content` nor
`RGE_CONTENT_DIR` was set. Passing `--content "My Game"` restored
the picture.

The X window's `_NET_WM_ICON` property held a 128 × 128 icon.
There was no window manager to draw it. Nobody listened to sound.
With Wine's audio drivers disabled, even this silent example failed
to start. The console reported `no default output device was reported`.
The desktop host requires an audio output device and has no silent
fallback.

Record the picture, any errors and the renderer under **Wine**.
Repeat on Windows before drawing conclusions about drivers,
shortcuts or installation there.

## Release Builds Without A Console Window

After testing, you can put this attribute at the very top of
`src/main.rs`, above the existing launcher.

<!-- BEGIN COMPILED: desktop-console -->

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```
<!-- END COMPILED: desktop-console -->

With Cargo's usual profiles, debug builds keep the console and
release builds use the Windows GUI subsystem. The switch follows
debug assertions if you customize profiles. Rebuild, repack and
launch again. A player may now see the game disappear without a
message if startup fails. Keep a console build for diagnosis.

## Give The Program An Icon

Use the [compiled window icon example](@/advanced/desktop.md#give-the-window-an-icon)
before building. Windows gets a picture up to 32 pixels on a side
for the title bar and up to 256 for the taskbar and window switcher.
Check each while the game is running.

Explorer reads the file icon from a Windows resource in the executable.
The engine doesn't embed that resource. For a one-off MSVC build,
put a real `icon.ico` beside `Cargo.toml`. Renaming a PNG won't
convert it. Save the line `1 ICON "icon.ico"` in `game.rc` beside it.
In a developer PowerShell with the Windows SDK's `rc.exe`, try these
commands from the project folder.

```powershell
rc.exe /fo game.res game.rc
cargo rustc --release --features native --bin my-game -- -C "link-arg=$PWD\game.res"
```

Check that the first command created `game.res` before running the
second. Copy the resulting executable immediately and inspect its
icon in Explorer. Only this link command includes the resource. For
repeat builds, automate the resource step in a build script.

## Saved Data

With the default backend, [saves](@/concepts/saving-data.md) go under
`%APPDATA%\<storage id>\`. Keep the storage ID stable across updates.
For a game with progress, save, exit and open a fresh extraction with
the same Windows account. Check that the saved value returns.

## Libretro Cores

For a [libretro core](@/tutorials/create-a-libretro-core.md), build the
library instead. On Windows use
`cargo build --release --features libretro --lib`. The Quick Start
package produces `my_game.dll` in the release folder. Load it in the
frontend with its content.
