# 0025. External dependency set and policy (Android host)

- Status: Superseded by 0028
- Date: 2026-10-30
- Supersedes: [0023](0023-external-dependencies.md)

## Context

The Android app host ([ADR 0024](0024-android-app-host.md)) reuses the
desktop runtime's crates, but needs the activity glue that winit already
wraps, APK asset reads and the app data path from the NDK, a logcat sink
for process stdio, and a few JNI calls to hide the system bars. `ndk`,
`libc`, and `jni-sys` are already in the dependency graph through winit and
cpal.

## Decision

Current set, by crate:

- `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
  feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
  (public through `WorkerMessage`), `postcard` (worker message encoding,
  private), `puremp3` (non-wasm).
- `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
- `engine-glow`: `glow`.
- `engine-native`, desktop and Android: `winit`, `glutin`, `glutin-winit`,
  `raw-window-handle`, `cpal`, `ringbuf`.
- `engine-native`, desktop only: `gilrs` (no Android backend).
- `engine-native`, Android only: winit's `android-native-activity` feature,
  `ndk` 0.9 (asset manager), `libc` (stdio-to-logcat pipe), `jni-sys` 0.3
  (raw JNI for immersive full screen; already used by `ndk`). Logcat itself is
  the NDK's `liblog`, linked directly.
- `engine-wasm`: `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys`.
- `engine-libretro`: `libretro-core` 1.0 from crates.io.
- Examples and doc snippets: `serde` with `derive`; `quick-xml`
  (custom-loader example).
- Never: `macroquad` or `miniquad` as hard dependencies.

Policy is unchanged from 0018: the assistant may add, replace, or remove a
dependency on its own judgment, records the reason in an ADR that supersedes
this one, and calls the change out in the PR description. Prefer pure-Rust
crates, put platform crates only in their host crate behind target `cfg`s, and
never use Git or absolute-path dependencies in a release.

## Consequences

- Android builds need the NDK for linking; `scripts/android/cargo.sh`
  configures it. No Java or Gradle toolchain is required.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
