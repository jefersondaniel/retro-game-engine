+++
title = "Run on Android"
weight = 6
template = "page.html"
+++

An Android build is your game packaged as an app you can install on a phone
or tablet. The app loads your game as a library, and the engine provides the
screen, touch, gamepad, and sound. Your game code does not change: the same
`Game` and the same `engine::run!(MyGame)` line work on the phone.

This walkthrough runs the repository's `bouncing-sprite` example on a phone,
then explains how to package your own game. Run commands from the repository
root.

## Prepare the build machine and the phone

You need:

- the Android SDK (platform jar and build-tools) and an NDK, for example
  under `~/Android/Sdk` and `~/Android/Sdk/ndk/<version>`;
- a JDK (the SDK's `apksigner` and the JDK's `keytool` run on it);
- the Rust targets for 32-bit and 64-bit ARM phones:

```sh
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
```

On the phone (Android 5.1 or newer), enable developer options and USB
debugging, connect it, and accept the prompt. `adb devices` should list it.

## Build, install, and start an APK

```sh
cargo rge apk -p bouncing-sprite --run
```

`cargo rge` runs the repository's own packaging tool. It builds the game
library with the `native` feature, writes an app manifest, copies the
example's asset folder `examples/assets` (named in its `Cargo.toml`) into the
APK, signs it with your development key,
installs it, and starts it full screen, with the status and navigation bars
hidden. Hold a finger on the screen and the flag follows it. Press Home and
reopen the app: it resumes where it was, still full screen.

The APK holds a 32-bit and a 64-bit ARM library, so it installs on every
phone, including 64-bit-only ones; that builds the game twice. Pass one
`--target`, for example `--target aarch64-linux-android`, for a faster build
while you test on one phone.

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

Your game loads files by paths from the repository root, so tell the
packager so, and name each folder it loads from, in `my-game/Cargo.toml`:

```toml
[package.metadata.rge]
content-root = ".."
assets = ["my-game/assets"]
```

Then:

```sh
cargo rge apk -p my-game --app-id com.example.mygame --label "My Game" --run
```

The app keeps each folder's path inside, so
`ctx.assets.load_image("my-game/assets/player.png")` from the
[Quick Start](@/quick-start/_index.md) loads the same file on the desktop and on the
phone. `--app-id` is the app's unique name on the phone, written like a
reversed web address; `--label` is the name under its icon. `--orientation portrait` switches the default landscape
orientation.

## Make it feel like a phone game

- **Touch:** the first finger is `ctx.input.pointer()`. Its primary button
  stays down until that finger lifts. Draw your own on-screen buttons if the
  game needs more than pointing.
- **Back:** the phone's Back button arrives as the system Back button and
  does not close the app by itself, so it can mean "back to the menu" in your
  game. No binding is needed. To quit from the title screen:

  ```rust
  if ctx.input.system().back().pressed() {
      ctx.host_effects.push(engine::HostEffect::RequestQuit);
  }
  ```
- **Gamepads:** buttons and the D-pad drive player 1 through the usual
  controller mapping.
- **Saving:** `ctx.storage` writes into the app's private data directory.

Continue with [Android app support](@/advanced/android.md) for lifecycle, graphics,
and current limits.
