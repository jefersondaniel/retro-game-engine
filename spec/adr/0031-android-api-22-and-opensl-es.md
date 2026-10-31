# 0031. Android apps run from API 22, with OpenSL ES audio

- Status: Accepted
- Date: 2026-10-30
- Supersedes: [0028](0028-external-dependencies.md)

## Context

[ADR 0024](0024-android-app-host.md) set the Android floor at API 26 (Android
8.0), only because cpal's Android backend plays through AAudio, which first
shipped in API 26. Built against API 22, the native runtime links everything
except `libaaudio`. Fire TV sticks of the Mali-450 generation run Fire OS 5
(Android 5.1, API 22) with a GLES2 GPU the renderer already supports, and they
are a target for the engine. Older cpal releases reached older Android through
Oboe, a C++ library built from source with the NDK.

## Decision

- Android apps run on API 22 (Android 5.1) or newer.
  `scripts/android/cargo.sh` links against API 22 by default, so newer NDK
  symbols cannot creep in, and `build_apk.sh` writes `minSdkVersion="22"`.
- On Android, native audio plays through OpenSL ES, with an Android simple
  buffer queue fed from the same output ring as the other native hosts. The
  host declares the few OpenSL ES entry points it uses and links the system
  `libOpenSLES` directly; no crate is added. Desktop and iOS keep cpal.
- APKs also list themselves on TV launchers: the activity has the
  `LEANBACK_LAUNCHER` category, and touch and leanback are optional features.
- Dependency set, by crate (only the native lines change from 0028):
  - `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
    feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
    (public through `WorkerMessage`), `postcard` (worker message encoding,
    private), `puremp3` (non-wasm).
  - `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
  - `engine-glow`: `glow`.
  - `engine-native`, desktop, Android, and iOS: `winit`, `raw-window-handle`,
    `ringbuf`.
  - `engine-native`, desktop and iOS: `cpal`.
  - `engine-native`, desktop and Android: `glutin`, `glutin-winit`.
  - `engine-native`, desktop only: `gilrs` (no Android or iOS backend).
  - `engine-native`, Android only: winit's `android-native-activity` feature,
    `ndk` 0.9 (asset manager), `libc` (stdio-to-logcat pipe), `jni-sys` 0.3
    (raw JNI for immersive full screen; already used by `ndk`). The NDK's
    `liblog` and `libOpenSLES` are linked directly.
  - `engine-native`, iOS only: `objc2` 0.5 (EAGL and Core Animation
    messages; the version winit uses) and `libc` (`dlsym` for GL entry
    points). The OpenGLES and QuartzCore system frameworks are linked
    directly.
  - `engine-wasm`: `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`,
    `web-sys`.
  - `engine-libretro`: `libretro-core` 1.0 from crates.io.
  - Examples and doc snippets: `serde` with `derive`; `quick-xml`
    (custom-loader example).
  - Never: `macroquad` or `miniquad` as hard dependencies.
- The dependency policy is unchanged from 0018.

## Consequences

- One Android audio path covers every supported version. Google marks OpenSL
  ES deprecated in favor of AAudio but still ships it. AAudio's lower latency
  on API 26+ devices would need a second backend chosen at run time
  (`dlopen`), deferred under "Android App Host Follow-ups" in
  `spec/backlog.md`.
- The host owns a small `unsafe` FFI surface (`device_opensles.rs`) that cpal
  used to cover; its layouts follow the NDK headers and change only with
  OpenSL ES 1.0.1, which is frozen.
- API 22 lacks later NDK libraries and calls (for example AAudio and
  `ASharedMemory`); host code that wants them must load them at run time.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
