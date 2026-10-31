# 0028. External dependency set and policy (iOS host)

- Status: Superseded by 0031
- Date: 2026-10-30
- Supersedes: [0025](0025-external-dependencies.md)

## Context

The iOS app host ([ADR 0027](0027-ios-app-host.md)) reuses the desktop
runtime's crates except glutin, which has no iOS backend. The host creates its
EAGL context itself, which needs Objective-C message sends and a way to
resolve GL entry points. winit already depends on `objc2` 0.5 on iOS, and
`libc` is in every native graph through cpal and winit.

## Decision

Current set, by crate:

- `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
  feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
  (public through `WorkerMessage`), `postcard` (worker message encoding,
  private), `puremp3` (non-wasm).
- `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
- `engine-glow`: `glow`.
- `engine-native`, desktop, Android, and iOS: `winit`, `raw-window-handle`,
  `cpal`, `ringbuf`.
- `engine-native`, desktop and Android: `glutin`, `glutin-winit`.
- `engine-native`, desktop only: `gilrs` (no Android or iOS backend).
- `engine-native`, Android only: winit's `android-native-activity` feature,
  `ndk` 0.9 (asset manager), `libc` (stdio-to-logcat pipe), `jni-sys` 0.3
  (raw JNI for immersive full screen; already used by `ndk`). Logcat itself is
  the NDK's `liblog`, linked directly.
- `engine-native`, iOS only: `objc2` 0.5 (EAGL and Core Animation messages;
  the version winit uses) and `libc` (`dlsym` for GL entry points). The
  OpenGLES and QuartzCore system frameworks are linked directly.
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

- iOS builds need Xcode's SDK and command-line tools on macOS; no Xcode
  project is required.
- `objc2` should move with winit: when winit's iOS backend moves to a newer
  `objc2`, move the host's dependency too, so the graph keeps one copy.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
