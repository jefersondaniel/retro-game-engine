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

Build one for the PlayStation Vita, which is experimental (x86_64 Linux; needs
Python 3.11):

```bash
scripts/vita/install_sdk.sh ~/vitasdk
export VITASDK=~/vitasdk
rustup toolchain install nightly-2026-09-01 --component rust-src
scripts/vita/build.sh platform-scene
```

The package is in `target/vita/`, for a console and for an emulator. Vita3K 0.2.1
skips two instructions that the engine uses, so test with
[this corrected one](https://github.com/jefersondaniel/Vita3K/tree/dynarmic-vqadd-vqsub-64).
ADRs [0106](spec/adr/0106-playstation-vita-host.md) and
[0114](spec/adr/0114-vita-games-outside-the-engine.md) have the decisions, and
[PlayStation Vita](docs/content/advanced/playstation-vita.md) how to install one and
how to package a game that is not in this repository.

## The Demo On The Releases Page

Each release offers the platform demo for Linux, Windows and the Vita. The
Platform demo workflow builds it, and the Release workflow attaches it with
`SHA256SUMS.txt`. A pull request that changes how it is built gets the same
files as artifacts of its run. If a release is missing them, run the Release
workflow by hand with the release's tag and **demo_only** ticked. Without it,
the run also publishes that tag's docs, over those of a newer release. Files
that are all there are kept; to replace them, delete `SHA256SUMS.txt` from the
release first.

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

## Writing A Host For A New Platform

A **host** is the part of the engine that
runs a game on one platform: it opens the window or surface, reads input,
drives frames, plays audio, and reads files. The engine ships hosts for
desktop, browsers, Android, iOS, and libretro. Supporting another platform
means writing a new host crate next to them, using the pieces in
`engine_core::host`; the game's `Game` code stays unchanged.

A host's main jobs, each with a building block in `engine_core::host`:

| Job | Building block |
|---|---|
| Create the game's renderer, audio, and assets | `RuntimeBuilder`: each part is taken once (`take_assets`, `take_renderer`, `take_audio_with_backend`) and stays on the game thread |
| Read files | Answer the asset requests with the platform's file access |
| Saved data | `StorageDriver`: finish its first load before creating the game, `pump` it after every frame, finish it on exit |
| Workers | `Workers::new(WorkerRegistry::for_game::<G>(), executor)`; `thread_workers::<G>()` gives one thread per worker. `pump` before every frame, `shutdown` on exit |
| Requests from the game | Apply each `HostEffect` (quit, fullscreen, window title) or ignore it if the platform cannot |

```rust
let mut runtime = engine_core::host::RuntimeBuilder::new()?;
let mut assets = runtime.take_assets()?;
let mut renderer = runtime.take_renderer(renderer_config)?;
let mut audio = runtime.take_audio_with_backend(audio_config, backend)?;
```

The engine's own hosts under `crates/` are the best reference:
`engine-native`, `engine-wasm` and `engine-libretro` (see
[ADR 0003](spec/adr/0003-workspace-crate-boundaries.md) for the crate
boundaries). A new host
is done when a game is seen and heard running on the platform, with input,
file loading, pausing in the background, and graphics resets all checked:
compiling for it does not show any of that.

[Platforms](https://jefersondaniel.com/retro-game-engine/concepts/host-targets/)
describes what games can rely on from every host.
