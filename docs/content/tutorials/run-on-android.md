+++
title = "Run on Android"
weight = 90
template = "page.html"
+++

Build an APK, the file Android installs as an app. Use one finger
to collect coins and check what survives a trip to the Home screen
and a fresh start.

| Evidence | What was checked |
| --- | --- |
| Artifact checked | The 32-bit ARM APK for lesson 07 passed signature verification. It contains the game library, launcher picture, font, music and coin sound. |
| Run on hardware | On a Cortex-A73/A53-class CPU with Adreno 506 running 32-bit Android 10, `cargo rge apk --run` installed the default two-target APK and opened the title in landscape. Injected touches played a round. A saved time survived a restart. |
| Resume | Sending the same `MAIN/LAUNCHER` request through adb before and after Home kept the round. Sending it after a CLI start lost the round. |
| Untested in this trial | A real finger, sound by ear, the coin ping separately, recent apps, tapping the app icon, icon appearance, controllers and other Android versions. |

Start with `my-game` from [Quick Start](@/quick-start/_index.md).
Keep its `Cargo.toml`, `src/main.rs` and the entire tutorial `assets/`
folder. Use [the complete lesson 07 game](@/tutorials/touch-controls.md#the-complete-game)
as `src/lib.rs`. The standing character from Quick Start alone has
no touch controls. You can skip browser export.

Run commands from `my-game`. If you haven't installed the packaging
tool yet, run `cargo install rge-cli --locked`.

## Prepare the build machine

Install these four tools alongside Rust.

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
  whose `keytool` makes your development key. Android Studio includes one.
  Set `JAVA_HOME` to the JDK folder that holds `bin/` or put its
  `bin` folder on the PATH.
- **The Rust targets** for 32-bit and 64-bit ARM phones:

  ```sh
  rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
  ```

The tool looks in the SDK location used by Android Studio. Set
`ANDROID_HOME` if you installed the SDK elsewhere. It uses the newest
NDK in the SDK unless `ANDROID_NDK_HOME` names another.

## Prepare the phone

On the phone (Android 5.1 or newer), open Settings > About phone and tap
**Build number** seven times to enable the developer options. Then turn on
**USB debugging** in Settings > System > Developer options, connect the phone
by USB, and accept the prompt that asks whether to allow this computer.
`adb devices` (in the SDK's `platform-tools` folder) should now list it as
`device`.

Put the SDK's `platform-tools` on your PATH. With just one phone
connected, check which app formats it accepts and whether the test
app already exists.

```sh
adb devices
adb shell getprop ro.product.cpu.abilist
adb shell pm path org.example.cointrial
```

If you see `unauthorized`, unlock the phone and accept the USB prompt.
Look for `armeabi-v7a` or `arm64-v8a` in the second command's output.
Even a 64-bit processor can have a 32-bit Android installation.
[Choose by the list Android reports](@/advanced/android.md#choose-a-target).

## Name your app

If the last command prints a package path, choose another unused ID
everywhere below. The installer can replace an app with the same ID.

Append this table to `Cargo.toml`. The launcher label is independent
of the title drawn in the game. Use a square picture from the pack.

```toml
[package.metadata.rge.android]
app-id = "org.example.cointrial"
label = "Coin Trial"
orientation = "sensorLandscape"
version-code = 1
icon = "assets/characters/beige_idle.png"
```

## Build, install, and start it

```sh
cargo rge apk --install
```

The tool builds both ARM libraries, bundles the assets and signs the
APK with a development key. It creates the key on first use. Look for
the printed APK path, normally `target/rge-android/my-game.apk`. Then
the tool asks Android to install the app. With several devices,
add `--device SERIAL` using the serial from `adb devices`. Use
`adb -s SERIAL` for the other phone commands too.

For the pause test, use adb to ask Android to start the app with the
`MAIN` action and `LAUNCHER` category. Repeat this command after Home.

```sh
adb shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n org.example.cointrial/android.app.NativeActivity
```

The shortcut `cargo rge apk --run` installs and starts the game, but
[using the adb command above to return can lose your round](@/advanced/android.md#when-returning-starts-a-new-game).
If you already used it, finish any round you care about, then run
`adb shell am force-stop org.example.cointrial` before the command above.

Look for **Collect the coins**, **Best --** on a clean install and
**Tap here to play**. If the app closes or stays blank, run
`adb logcat -s engine` and open **Coin Trial** again. Check the first
error for a missing file or graphics failure.
[Inspect the APK](@/advanced/android.md#inspect-the-apk) if the
wrong files reached the phone.

## Make it feel like a phone game

![Control diagram with LEFT and RIGHT across the bottom and MENU at the top right.](../../course/07-controls.svg)

The engine reports the first finger as a pointer. The game decides
where walking works. Here is the start of `direction` in `src/lib.rs`,
already in the complete game.

<!-- BEGIN COMPILED: android-walk -->

```rust
    let pointer = ctx.input.pointer();

    if pointer.primary().is_down() {
        if let Some(position) = pointer.position() {
            if position.y >= 296.0 {
                return if position.x < 320.0 { -1.0 } else { 1.0 };
            }
        }
    }
```
<!-- END COMPILED: android-walk -->

Tap **Tap here to play** and lift. Turn up media volume and listen
for music. Hold **RIGHT** on the ground until the first coin disappears.
Listen for a ping and check for **Coins 1/8** with a **LEFT** hint.
Slide left across the middle without lifting. The character should turn.
Slide up off the ground to stop. The bottom 64 rows of the 640 × 360
picture count even when your finger misses the letters. The camera
moves the scenery while the touch areas stay put.

![Android 10 after the first pickup. Coins 1/8 and LEFT appear above the character. The next coin is just visible at the left edge.](../../course/android-first-coin.png)

On the phone, `adb shell input` supplied the touches. One continuous
slide from right to left collected the first two coins. Lifting or
sliding up off the ground stopped the character.

Tap **MENU** to return to the title. In the Android 10 trial, an injected
tap on **MENU** and a Back key sent with `adb shell input keyevent`
each returned to the title. Back only works here
if the game receives it. On Android 16 or newer, apps targeting API 36
or higher [do not receive that key by default](@/advanced/android.md#policies-your-game-owns).
The Android 16 limit comes from code and Android documentation.
It was not tested on that version. Start another round and use Home for the next test.

## Check a pause and a fresh start separately

1. Collect one coin and lift your finger. Note the time and score.
   Send Home with `adb shell input keyevent KEYCODE_HOME` and wait
   five seconds. Listen for the music to stop. Repeat the
   `adb shell am start` command above. On the test phone the same process
   kept the round and score, and the clock skipped the five seconds
   away. Android's `dumpsys audio` showed the player started, paused
   and started again. Listen for yourself and check the next touch.
2. Tap **MENU** and start a fresh round. Follow the hint after each
   pickup. Go right, left, right, right, left, right, right, left.
   Keep holding when the direction repeats. Collect all eight within
   25 seconds. On a first win look for **New best!** and wait for
   **Saved**. Write down the time. **Session only** or **Save failed**
   means you cannot count on finding it after a restart.
3. Stop the app and start a new process with the commands below.
   Look for the title with the same **Best** time. Only the record
   is saved. Returning from Home alone cannot prove it reached storage.

```sh
adb shell am force-stop org.example.cointrial
adb shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n org.example.cointrial/android.app.NativeActivity
```

![The Android result screen shows New best! 21.4 s and Saved beside the best time.](../../course/android-saved.png)

After the forced stop and restart, the phone showed **Best 21.4 s**
on the title screen. Compare your own time across the two screens.

When finished, `adb uninstall org.example.cointrial` removes the
test app **and its private saves**. Keep it installed if you want to
try [updating the APK or changing its icon](@/advanced/android.md#build-and-run-an-apk).
