+++
title = "Android app support"
weight = 90
+++

Choose which phones can install your APK, give it a launcher icon and
check the file before handing it to a tester. For a first install and
a playable test, start with [Run on Android](@/tutorials/run-on-android.md).

| Evidence | Scope |
| --- | --- |
| Artifact checked | Signed lesson 07 APKs with a single 32-bit ARM library and with both ARM libraries. The second included an adaptive icon definition and foreground. |
| Run on hardware | Earlier native apps installed, drew frames, ran audio and paused and resumed on Cortex-A7 with Mali-450, Adreno 308 and Mali-T720 hardware. Touch mapping worked on a 32-bit Mali-T720 system. |
| CLI on hardware | The default APK installed and launched on a Cortex-A73/A53-class CPU with Adreno 506 running 32-bit Android 10 (`armeabi-v7a`). Injected touches included MENU. Back and Home were sent with `adb shell input keyevent`. Back returned to the title. Saving, loading after a forced stop and uninstall worked. Resume depended on how the game started. |
| Untested in this trial | Finger input, recent apps, tapping the app icon, icon appearance, controllers and other Android versions. Android reported the audio player pausing and restarting. Nobody listened or checked the coin sound separately. Earlier controller checks used software pads. |

## Requirements

- Android 5.1 (API 22) or newer. Audio output uses OpenSL ES.
- OpenGL ES 2.0 or newer and an ARM app format from the table below.
  Use a processor with NEON for the default 32-bit build.
- On the build machine: [`rge-cli`](https://crates.io/crates/rge-cli)
  (`cargo install rge-cli --locked`), the Android SDK (a platform,
  build-tools and platform-tools), an NDK, a JDK for `apksigner` and
  `keytool`, and the Rust targets:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
```

`cargo rge apk` finds the SDK through `ANDROID_HOME` (or `ANDROID_SDK_ROOT`,
else the folder Android Studio installs it to) and the NDK through
`ANDROID_NDK_HOME` (or `ANDROID_NDK_ROOT`), else the newest NDK under the
SDK's `ndk/` folder, and sets the NDK's compilers and linker for Cargo. The
NDK must still build for Android 5.1 (API 22). `keytool` comes from
`JAVA_HOME` (the JDK's folder, which holds `bin/`), else the `PATH`. [Run on Android](@/tutorials/run-on-android.md)
walks through installing them.

## Build and run an APK

Keep the [Quick Start manifest](@/quick-start/_index.md) settings
`crate-type = ["cdylib", "rlib"]` under `[lib]` and
`native = ["engine/native"]` under `[features]`. The tool builds the
library with `native`. Android's `NativeActivity` loads that library
through the entry point supplied by `engine::run!`. Keep the same
game and desktop launcher.

Run **one** of these commands beside the game's `Cargo.toml`.

| Command | Result |
| --- | --- |
| `cargo rge apk` | Build and sign without a phone |
| `cargo rge apk --install` | Also install or replace the app through USB |
| `cargo rge apk --run` | Also start the installed app. [Check the resume limitation](#when-returning-starts-a-new-game) before testing Home. |
| `cargo rge apk --release --out trial.apk` | Build an optimized copy for timing tests |

The default file is `rge-android/<package>.apk` under Cargo's target
directory. Another build of that package can overwrite it, even if
you change targets or profiles. Use distinct `--out` names for copies
you want to compare.

Edit the existing Android table in the game's `Cargo.toml`, or add it
once. Here is a second build of the tutorial app.

```toml
[package.metadata.rge.android]
app-id = "org.example.cointrial"
label = "Coin Trial"
orientation = "sensorLandscape"
version-code = 2
targets = ["thumbv7neon-linux-androideabi", "aarch64-linux-android"]
icon = "assets/characters/beige_idle.png"
```

Keep the ID and signing key stable to update the installed copy and
keep its private data. Changing the ID creates a separate app. Choose
an ID under a domain you control before sharing your own game. The
default `dev.retrogameengine.<package>` is a placeholder. The launcher
label defaults to the package name. Android gets the version name from
Cargo. Raise the integer version code (default 1) for each update.

The default `sensorLandscape` allows either landscape direction.
Try `--orientation portrait` for an upright game. Flags override the
corresponding settings for one build. For a network game, add
`permissions = ["android.permission.INTERNET"]` to the table.

The tool creates a debug key in the user's `.android/debug.keystore`
if missing. Set `ANDROID_DEBUG_KEYSTORE` to choose another debug
keystore. Even `--release` uses development signing. Store signing
is outside this command.

## Choose a target

Run `adb shell getprop ro.product.cpu.abilist`. Each entry names a
binary format (ABI) accepted by this Android installation.

| Reported ABI | Rust target for a single build |
| --- | --- |
| `armeabi-v7a` with NEON | `thumbv7neon-linux-androideabi` |
| `arm64-v8a` | `aarch64-linux-android` |

For a 32-bit Android installation on a Cortex-A53, for example, run

```sh
rustup target add thumbv7neon-linux-androideabi
cargo rge apk --target thumbv7neon-linux-androideabi --run
```

A single target saves build time. If both formats appear, either
can be used. Keep both defaults for a mixed group of
testers. Each `--target` contributes to a new list replacing the entire
manifest list. An x86-only device has no matching target.

For a 32-bit build that does not assume NEON, ask for
`--target armv7-linux-androideabi` (after
`rustup target add armv7-linux-androideabi`). Both 32-bit targets go into the
APK's `lib/armeabi-v7a/` folder, so an APK holds one or the other. Use
this alternative to compare performance. It does not establish support
for older processors without NEON. Rust can still need more registers
than those chips have, and C dependencies may still use NEON.

## The app's icon

The tutorial's 128 × 128 square PNG is enough to test packaging.
For finished artwork put these files under `icons/` beside `Cargo.toml`
and replace the single icon line in the Android table.

```toml
icon = "icons/icon.png"
icon-foreground = "icons/foreground.png"
icon-background = "#1e2933"
```

- Draw a complete square PNG, ideally 192 × 192, for Android 7 and older.
- For Android 8 and newer, draw a transparent square PNG at 432 × 432.
  Keep important details inside the central circle 264 pixels across.
  The launcher can crop the foreground and background to different shapes.
  Check the outline on the launcher after installation.

The foreground and color go together and require the older icon too.
Omit both to use just the single picture, which newer launchers may
shrink onto a white background. Omit all three for Android's default.

Any icon flag replaces **all three** settings. Paths in the table start
beside the manifest. Flag paths start in the current directory.
To test both layers in a shell, quote the color so the shell keeps the
`#`.

```sh
cargo rge apk --icon icons/icon.png --icon-foreground icons/foreground.png --icon-background '#1e2933'
```

## Inspect the APK

Open the APK as a ZIP or use the SDK build tools on your PATH.
For the tutorial's default output, run

```sh
apksigner verify target/rge-android/my-game.apk
aapt dump badging target/rge-android/my-game.apk
unzip -l target/rge-android/my-game.apk
```

Check the verifier's exit status, then compare the package ID, version
code, launch activity (`android.app.NativeActivity`) and `native-code`
list with your choices. Look under `lib/<ABI>/` for each game library.

The default `assets/` folder goes inside Android's own `assets/`.
Expect `assets/assets/sounds/coin.wav` in the archive and keep
`assets/sounds/coin.wav` in game code. To bundle different folders,
set `assets` under `[package.metadata.rge]` or repeat `--assets` with
paths relative to the content root. The flags replace the list.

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

For example, put `no-compress = ["pak"]` in the Android table for
large packs. Repeating `--no-compress` replaces that list.

| Symptom | What to check |
| --- | --- |
| NDK cannot link API 22 | Select an NDK that still has API 22 libraries, such as r27, with `ANDROID_NDK_HOME`. |
| No matching ABIs | Compare the phone's list with the APK's `native-code` line. Rebuild for a shared format. |
| Update incompatible | Check which key signed the installed copy. Use the original key or a separate test ID to avoid deleting saves. |
| Version downgrade | Check the installed version code and raise yours. |
| App opens then closes | Read `adb logcat -s engine` while launching. Verify asset paths and case against the archive. |

## When returning starts a new game

On the Android 10 phone, the trial started the game with
`cargo rge apk --run` and sent Home during play with `adb shell input keyevent`.
To return, the tester sent a start request with `adb shell am start`
using the `MAIN` action and `LAUNCHER` category. The round was lost.
This happened twice. The log showed `EventLoop can't be recreated`,
the process exited and Android started a fresh game at the title.
The saved record survived. The desktop advice in that error does
not apply to Android.

For a pause test, use `--install` and [the adb start command](@/tutorials/run-on-android.md#build-install-and-start-it)
for both the first start and the return. With the same `MAIN/LAUNCHER` request
both times, the phone kept the process, round and score across five
seconds on Home. The game clock did not count that time.

The code explains the difference. The CLI runs `am start -n` with
the activity name alone. The trial’s return command also specified the
`MAIN` action and `LAUNCHER` category. The manifest leaves the launch mode at Android's
default (`standard`), which permits a second activity. In the failed
trial Android created one in the running process. The host tried to
create a second event loop, which the process cannot do.

The same limit applies if a configuration change outside the manifest's
handled list starts the host again in the same process. This follows
from the code. The trial did not trigger a configuration change.
A fresh process can create its own loop.

## What the host does for you

- **Graphics:** a GLES 3.0 context, falling back to GLES 2.0, running the same
  GLES2-baseline renderer as the other hosts.
- **Full screen:** the app runs in sticky immersive mode. The status and
  navigation bars are hidden and the game's logical viewport fits the whole
  screen. A swipe from the screen edge shows the bars for a moment, and they
  hide again by themselves. The host re-applies immersive mode on resume and
  whenever the app regains focus.
- **Pause and resume:** when the app goes to the background, the host stops
  frames and pauses audio. The host keeps textures if the
  graphics context survives. If Android ends the process, the next
  launch creates a new game. Save important progress during play.
- **Input:** the first finger down is the pointer, and its primary button is
  held until that finger lifts. The host maps Back and Menu key events it receives to
  `SystemButton::Back` and `SystemButton::Menu`.
- **Controllers:** each pad takes the first free slot and keeps it while
  connected. By default slot 0 drives player 1, slot 1 drives player 2
  if declared, and so on. Extra slots start unassigned.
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

- **Back.** Provide an on-screen way back. The host relies on
  `KEYCODE_BACK` for `ctx.input.system().back()`. On Android 16 or newer,
  [Android stops sending that key by default](https://developer.android.com/about/versions/16/behavior-changes-16#predictive-back)
  to apps targeting API 36 or higher. The CLI targets the newest installed
  SDK platform and the generated manifest does not opt out of predictive
  back. Installing a newer SDK can therefore change Back behavior when
  you rebuild. This conclusion comes from the code and Android's documented
  change. It has not been verified on a device.
- **Touch controls.** There is no on-screen gamepad. Design for the pointer, or
  draw your own touch buttons and read the pointer position.
- **Quitting** ends the app process, and the next launch starts fresh.

The host does not expose multiple simultaneous touches or analog
trigger values. If the graphics context is lost on resume, the game
stops with an error. The host cannot rebuild its textures.
