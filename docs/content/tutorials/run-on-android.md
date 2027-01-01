+++
title = "Run on Android"
weight = 90
template = "page.html"
+++

An Android build is your game packaged as an app you can install on a phone
or tablet. The app loads your game as a library, and the engine provides the
screen, touch, gamepad, and sound. Your game code does not change: the same
`Game` and the same `engine::run!(Course)` line work on the phone.

This tutorial packages the `my-game` folder from the
[Quick Start](@/quick-start/_index.md) (or any game you made from it) and
starts it on a phone connected by USB. Run the commands in your game's
folder. If you skipped the browser part of Quick Start, install the
packaging tool first with `cargo install rge-cli --locked`.

The engine has run on Android phones. APKs from this command have been
checked as files. Installing and launching one on a phone with this
command still needs a device check.

## Prepare the build machine

You need four things besides Rust:

- **The Android SDK**, with a platform, the build-tools and the
  platform-tools (for `adb`). The easiest way is
  [Android Studio](https://developer.android.com/studio): open its SDK
  Manager, and under SDK Tools also tick **NDK (Side by side)**. Without
  Android Studio, install the
  [command-line tools](https://developer.android.com/studio#command-line-tools-only)
  and run their `sdkmanager`, for example:

  ```sh
  sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
  ```

- **The NDK**, Android's C compilers and linker, which build the game's
  native library: the same SDK Manager installs it into the SDK's `ndk/`
  folder.
- **A JDK** (Java 17 or newer), whose `java` runs the SDK's signing tool and
  whose `keytool` makes your development key. Android Studio brings one; or
  install one, for example `sudo apt install openjdk-17-jdk` on Debian and
  Ubuntu, `sudo dnf install java-17-openjdk-devel` on Fedora, or
  [Temurin](https://adoptium.net) on Windows and macOS. Set `JAVA_HOME` to the
  JDK's folder (the one that holds `bin/`), or put its `bin` folder on the
  `PATH`.
- **The Rust targets** for 32-bit and 64-bit ARM phones:

  ```sh
  rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
  ```

`cargo rge apk` finds the SDK in the folder Android Studio installs it to
(`~/Android/Sdk` on Linux, `~/Library/Android/sdk` on macOS,
`%LOCALAPPDATA%\Android\Sdk` on Windows), or wherever `ANDROID_HOME` points,
and uses the newest NDK inside it unless `ANDROID_NDK_HOME` names another.

## Prepare the phone

On the phone (Android 5.1 or newer), open Settings > About phone and tap
**Build number** seven times to enable the developer options. Then turn on
**USB debugging** in Settings > System > Developer options, connect the phone
by USB, and accept the prompt that asks whether to allow this computer.
`adb devices` (in the SDK's `platform-tools` folder) should now list it as
`device`.

## Name your app

Every Android app has a unique id, written like a reversed web address, and
a name shown under its icon. Add them to your game's `Cargo.toml`:

```toml
[package.metadata.rge.android]
app-id = "com.example.my_game"
label = "My Game"
```

Use a domain you own for the id, or anything unique for apps you only try
on your own phone. Without these lines the app is called after your package
and gets a placeholder id. Two more settings are worth knowing:
`orientation = "portrait"` for a game held upright (the default is landscape,
either way up), and `version-code`, a whole number you raise for each release
you hand out. To give the app a picture of its own, see
[The app's icon](@/advanced/android.md#the-app-s-icon).

## Build, install, and start it

```sh
cargo rge apk --run
```

The command builds your game library with the `native` feature for both
32-bit and 64-bit ARM, so the app covers 32-bit ARM phones (armeabi-v7a
with NEON) and 64-bit ARM phones, including 64-bit-only devices. It writes an app manifest, copies your `assets`
folder into the app, signs it with your development key (it makes one the
first time), installs it on the phone with `adb`, and starts it full screen.
Your files keep their paths inside the app. The first game requests
`assets/characters/beige_idle.png` on the phone just as it does on
desktop.

With the Quick Start file, look for a character standing still against
the blue sky. The walking lesson needs direction buttons. Packaging a
game does not add touch controls to it.

The app is written to `target/rge-android/my-game.apk`; you can send that file
to other phones and install it there. A few useful options:

- `--device SERIAL` picks one phone when several are connected; `adb devices`
  lists their serials.
- `--target aarch64-linux-android` builds for that one target only, which
  is faster while you test on a phone you know: most phones of the last years
  are 64-bit (`aarch64-linux-android`); older ones need
  `thumbv7neon-linux-androideabi`.
- `--release` builds the faster release version. It is still signed with your
  development key: it is for testing on your own devices, not for an app
  store.
- `--install` installs the app without starting it; leave out both to only
  build it.

Press Home and reopen the app: it resumes where it was, still full screen.

Read engine reports and panic messages from the phone:

```sh
adb logcat -s engine
```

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
- **Gamepads:** with the default one-player configuration, the pad in
  slot 0 drives player 1. Assign other slots through `ctx.input_bindings`.
- **Saving:** `ctx.storage` writes into the app's private data directory.

Continue with [Android app support](@/advanced/android.md) for lifecycle, graphics,
and current limits.
