# retro-game-engine

`retro-game-engine` is a portable 2D Rust game framework with one shared
`Game` implementation per project and host runners for native desktop, Android
apps, iOS apps, web (wasm), and libretro.

- Documentation: <https://jefersondaniel.github.io/retro-game-engine/>, with a
  quick start, tutorials, the API reference and examples that run in the
  browser.
- On crates.io the engine is [`rge-engine`](https://crates.io/crates/rge-engine).
  A game depends on it alone; its library is called `engine`:

  ```toml
  [dependencies]
  rge-engine = "0.9.0" # x-release-please-version
  ```

  The other `rge-*` crates are its parts: hosts, renderers, audio, files.

## Desktop Quick Start

Desktop games launch through the public engine facade:

```rust
engine::run!(MyGame);
```

Shared examples that are marked native-supported have a thin desktop launcher
that calls the same macro. Run one from the workspace root with the `native`
feature:

```bash
cargo run -p clear-color --features native
```

Audio-bearing native examples use the operating system output device through
the desktop audio backend. Missing devices, unsupported formats, or permission
errors are reported as startup/runtime errors.
Production desktop launch does not fall back to silent playback.
The private visual smoke fixtures may use a smoke-only silent backend so
rendering can be captured on virtual-display machines, but real audio proof is
handled by the separate audio callback smoke.

On Windows the same command works with the MSVC toolchain. To build a Windows
`.exe` from Linux or macOS and run it under Wine, see
[`docs/content/advanced/windows.md`](docs/content/advanced/windows.md).

## Android Quick Start

Android apps reuse the native host. Package an example as a debug-signed APK
and run it on a phone connected with USB debugging:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
scripts/android/build_apk.sh -p bouncing-sprite --assets examples/assets --run
adb logcat -s engine
```

The script needs the Android SDK, an NDK (found through `ANDROID_NDK_HOME` or
`~/Android/Sdk/ndk`), a Java runtime, and `zip`. See
[`docs/content/tutorials/run-on-android.md`](docs/content/tutorials/run-on-android.md).

## iOS Quick Start

On a Mac with Xcode, iOS apps reuse the native host too. Build an example as
an app and run it in the iOS Simulator:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/ios/build_app.sh -p bouncing-sprite --assets examples/assets --run
```

Apps target iOS 15 and newer. Physical devices need a signing identity and a
provisioning profile; see
[`docs/content/advanced/ios.md`](docs/content/advanced/ios.md).

## Desktop Verification

For the desktop production-readiness gate, run:

```bash
./scripts/verify_production_desktop.sh
```

The verifier runs workspace tests, native example launch checks, native visual
capture checks, real-device native audio callback smoke, wasm checks, libretro
dependency-isolation checks and source inspections for platform routing. It is
strict by default: unavailable display/audio hardware
are recorded separately and still make the command fail because they do not
prove production support.

For headless diagnostics that should keep a report without claiming full
production proof:

```bash
PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE=1 ./scripts/verify_production_desktop.sh
```

More example-specific commands and smoke-test details live in
[`examples/README.md`](examples/README.md).

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
