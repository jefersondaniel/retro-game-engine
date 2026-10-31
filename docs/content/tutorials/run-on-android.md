+++
title = "Run a game on Android"
weight = 5
template = "page.html"
+++

An Android build is your game packaged as an app. The phone's activity loads
your game library, and the engine's native host supplies the screen, touch,
gamepad keys, and audio. Your game still implements `Game` and starts with
`engine::run!(MyGame)`. Nothing in the game code changes.

This walkthrough runs the repository's `bouncing-sprite` example on a phone,
then explains how to package your own game. Run commands from the repository
root.

## Prepare the build machine and the phone

You need:

- the Android SDK (platform jar and build-tools) and an NDK, for example
  under `~/Android/Sdk` and `~/Android/Sdk/ndk/<version>`;
- a Java runtime (the SDK's `apksigner` and `keytool` run on it) and `zip`;
- the Rust targets for 32-bit and 64-bit ARM phones:

```sh
rustup target add armv7-linux-androideabi aarch64-linux-android
```

On the phone (Android 5.1 or newer), enable developer options and USB
debugging, connect it, and accept the prompt. `adb devices` should list it.

## Build, install, and start an APK

```sh
CARGO_BUILD_JOBS=2 scripts/android/build_apk.sh -p bouncing-sprite --assets examples/assets --run
```

The script builds the game library with the `native` feature, writes an app
manifest, copies `examples/assets` into the APK, signs it with your debug key,
installs it, and starts it full screen, with the status and navigation bars
hidden. Hold a finger on the screen and the flag follows it. Press Home and
reopen the app: it resumes where it was, still full screen.

The default target is 32-bit ARM, which every phone can run. Add
`--target aarch64-linux-android` (the flag can repeat) to include a 64-bit
library as well.

Read engine reports and panic messages from the phone:

```sh
adb logcat -s engine
```

## Package your own game

Your game crate needs the same shape it already uses for desktop:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[features]
native = ["engine/native"]
```

Then name the crate and each asset directory your game loads from:

```sh
scripts/android/build_apk.sh -p my-game --assets assets --app-id com.example.mygame --label "My Game" --run
```

Each `--assets` directory keeps its workspace-relative path inside the APK, so
`ctx.assets.load_image("assets/player.png")` loads the same file on desktop and
on the phone. `--orientation portrait` switches the default landscape
orientation.

## Make it feel like a phone game

- **Touch:** the first finger is `ctx.input.pointer()`. Its primary button
  stays down until that finger lifts. Draw your own on-screen buttons if the
  game needs more than pointing.
- **Back:** the Back key arrives as `SystemButton::Back` and does not close the
  app by itself. Bind it with `ActionBinding::system("back", SystemButton::Back)`
  and, on your title screen, push `HostEffect::RequestQuit` onto
  `ctx.host_effects`.
- **Gamepads:** buttons and the D-pad drive player 1 through the usual
  controller mapping.
- **Saving:** `ctx.storage` writes into the app's private data directory.

Continue with [Android app support](/advanced/android/) for lifecycle, graphics,
and current limits.
