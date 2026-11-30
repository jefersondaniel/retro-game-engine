# Contributing

This page is for working on the engine itself. To make a game with it, start
with the [documentation](https://jefersondaniel.com/retro-game-engine/).

[`AGENTS.md`](AGENTS.md) is the working agreement for changes: where the
design records live (`spec/`), how to verify a change, and the commit format.
[`examples/README.md`](examples/README.md) has the commands for every example
on every host. [`docs/README.md`](docs/README.md) covers the documentation
site, and [`docs/coverage-matrix.md`](docs/coverage-matrix.md) (generated)
maps the engine guide's sections to the pages and examples that teach them.

## Running The Examples

Examples are packages of this workspace. Run one on the desktop from the
repository root with the `native` feature:

```bash
cargo run -p clear-color --features native
```

On Windows the same command works with the MSVC toolchain. To build a Windows
`.exe` from Linux or macOS and run it under Wine, see
[`docs/content/advanced/windows.md`](docs/content/advanced/windows.md).

Build one for the browser and serve it on `http://127.0.0.1:3000/` (needs the
`wasm32-unknown-unknown` target and the `wasm-bindgen` CLI at the version
`Cargo.lock` pins; `cargo rge` is this repository's alias for its `rge-cli`):

```bash
cargo rge web -p bouncing-sprite --serve
```

Package one as a development-signed Android APK and run it on a phone
connected with USB debugging (needs the Android SDK, an NDK found through
`ANDROID_NDK_HOME` or the SDK's `ndk/` folder, and a JDK):

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
cargo rge apk -p bouncing-sprite --run
adb logcat -s engine
```

On a Mac with Xcode, build one as an iOS app and run it in the Simulator:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo rge ios -p bouncing-sprite --run
```

## Desktop Audio

Native examples with sound use the operating system output device through the
desktop audio backend. Missing devices, unsupported formats, or permission
errors are reported as startup or runtime errors. Production desktop launch
does not fall back to silent playback. The private visual smoke fixtures may
use a smoke-only silent backend so rendering can be captured on virtual-display
machines; real audio proof is handled by the separate audio callback smoke.

## Desktop Verification

For the desktop production-readiness gate, run:

```bash
./scripts/verify_production_desktop.sh
```

The verifier runs workspace tests, native example launch checks, native visual
capture checks, real-device native audio callback smoke, wasm checks, libretro
dependency-isolation checks and source inspections for platform routing. It is
strict by default: unavailable display or audio hardware is recorded
separately and still makes the command fail, because it does not prove
production support.

For headless diagnostics that keep a report without claiming full production
proof:

```bash
PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE=1 ./scripts/verify_production_desktop.sh
```
