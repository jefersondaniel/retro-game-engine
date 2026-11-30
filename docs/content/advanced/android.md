+++
title = "Android app support"
weight = 90
+++

On Android, your game runs as a regular app. The engine's native desktop runtime
runs inside an Android `NativeActivity`, so the game crate, `Game`
implementation, and `engine::run!(MyGame)` line are the same ones you use on
desktop. Only the packaging differs.

## Requirements

- Android 5.1 (API 22) or newer. Audio output uses OpenSL ES.
- 32-bit (`armeabi-v7a`) ARM with NEON, or 64-bit (`arm64-v8a`) ARM. The
  32-bit build requires NEON. Every Android device that shipped with
  Android 5.0 or later has it; a device that shipped with an older version
  and was updated to 5.1 is not covered by that, and has not been checked.
- On the build machine: the Android SDK (a platform jar and build-tools), an
  NDK, a JDK for `apksigner` and `keytool`, and the Rust targets:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
```

`cargo rge apk` finds the SDK through `ANDROID_HOME` (or `ANDROID_SDK_ROOT`,
else Android Studio's default folder) and the NDK through `ANDROID_NDK_HOME`,
or the newest NDK under the SDK's `ndk/` folder, and sets the NDK's compilers
and linker for Cargo.

## Build and run an APK

Your game library needs `crate-type = ["cdylib", "rlib"]` and the same local
`native` feature that forwards to `engine/native` on desktop. Then:

```bash
cargo rge apk -p my-game --run
```

The command builds the `cdylib`, writes a manifest with no Java code, copies
the game's asset folders (`assets/`, or the `assets` list in
`[package.metadata.rge]`) into the APK's `assets/` folder, signs the APK with
the development key (also with `--release`), and with `--run` installs and
starts it through `adb`. Asset paths stay as on desktop: a game that loads
`assets/player.png` there loads the same path from the APK. The settings below
can also live in `[package.metadata.rge.android]` (see the
[rge-cli README](https://github.com/jefersondaniel/retro-game-engine/tree/main/tools/rge-cli)).

Useful options:

| Option | Default |
|---|---|
| `--target aarch64-linux-android` (repeatable, replaces the default) | `thumbv7neon-linux-androideabi` and `aarch64-linux-android` |
| `--orientation portrait` | `sensorLandscape` |
| `--app-id com.example.mygame` | `dev.retrogameengine.<crate>`, a placeholder |
| `--version-code 2` | `1` |
| `--release` | debug profile |
| `--no-compress pak` (repeatable) | The build tools choose: most files are compressed |

By default the APK holds both 32-bit and 64-bit code, so it installs on
64-bit-only phones too; pass one `--target` for a faster build that only
runs on that kind of phone.
For a 32-bit build that does not assume NEON, ask for
`--target armv7-linux-androideabi` (after
`rustup target add armv7-linux-androideabi`). Both 32-bit targets go into the
APK's `lib/armeabi-v7a/` folder, so an APK holds one or the other. The
NEON-free build is there to measure what NEON changes: loops the compiler
would have turned into NEON code stay scalar. It is not known to reach the
rare old chips without NEON: they have 16 double registers, and both the code
Rust builds for this target and its prebuilt standard library use 32. Only
its Rust code is NEON-free; C that a dependency builds with the NDK's
compiler can still use NEON.

Packaging compresses most assets, which keeps the APK small and is what you
want for files you load whole. A file you read in small parts with
`load_binary_range` is the exception, because reaching a late part of a
compressed file means decompressing everything before it.
`--no-compress` stores files with that ending as they are, so each read goes
straight to its bytes, at the price of a bigger APK.
[Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file)
has the numbers. A big file you load with `load_binary_mapped` is the other
exception: stored, it is mapped from the APK instead of copied into the game's
memory; compressed, it is copied
([Keeping big files out of memory](@/concepts/assets-loading.md#keeping-big-files-out-of-memory)).

Read the host's reports and any panic message with `adb logcat -s engine`.
[Run a game on Android](@/tutorials/run-on-android.md) walks through the first
build step by step.

## What the host does for you

- **Graphics:** a GLES 3.0 context, falling back to GLES 2.0, running the same
  GLES2-baseline renderer as the other hosts.
- **Full screen:** the app runs in sticky immersive mode. The status and
  navigation bars are hidden and the game's logical viewport fits the whole
  screen. A swipe from the screen edge shows the bars for a moment, and they
  hide again by themselves. The host re-applies immersive mode on resume and
  whenever the app regains focus.
- **Pause and resume:** when the app goes to the background, the host stops
  frames and pauses audio. The GL context and every loaded texture survive,
  so nothing reloads on resume.
- **Input:** the first finger down is the pointer, and its primary button is
  held until that finger lifts. The Back and Menu keys arrive as
  `SystemButton::Back` and `SystemButton::Menu`.
- **Controllers:** each pad takes the first free slot and keeps it while
  connected, so slot 0 drives player 1 and slot 1 player 2, as on desktop.
  Plugging a pad in or out shows in `ctx.input.controllers()` within a second,
  with its name. A pad's Back button is `ControllerButton::Select` there and
  doesn't reach `SystemButton::Back`, so B or Back on a pad never closes your
  game. A device with only a D-pad and a center key works as a pad too, until
  a real pad connects, and its arrows also count as keyboard arrows. See
  [Input](@/concepts/input.md). A pad Android has no layout for can read its right
  stick as triggers until it is first used, so don't ask players to press a
  trigger as the very first thing in a controls screen.
- **Storage:** `ctx.storage` saves into the app's private data directory.

## Policies your game owns

- **Back.** The Back gesture or button does not close the app; your game
  sees it as `ctx.input.system().back()`. Go back one screen, and on the
  title screen push `engine::HostEffect::RequestQuit` onto
  `ctx.host_effects` to quit
  ([Run on Android](@/tutorials/run-on-android.md) shows this).
- **Touch controls.** There is no on-screen gamepad. Design for the pointer, or
  draw your own touch buttons and read the pointer position.
- **Quitting** ends the app process, and the next launch starts fresh.

Not covered yet: analog trigger values, multi-touch,
store-ready release signing, and devices that lose the GL context on resume
(the game then stops with an error instead of rebuilding its textures).
