# 0038. Game logging through the `log` facade, and window host effects

- Status: Superseded by [0050](0050-keep-the-screen-on.md) (dependency set only; the logging and window-effect decisions stand)
- Date: 2026-10-31
- Supersedes: [0031](0031-android-api-22-and-opensl-es.md)

## Context

`HostEffect::ReportError` was the only portable output. Libretro shows every
report on screen, and `eprintln!` from game code is lost in the browser and
on Android. Games that read user content need to log warnings at a level
without alarming the player. Games also had no way to go fullscreen or hide
the cursor. This ADR restates 0031's dependency set with one addition; its
Android decisions (API 22 floor, OpenSL ES audio) stand unchanged.

## Decision

- `engine-core` depends on `log` 0.4 and re-exports it as `engine::log`.
  Games and their libraries log with `engine::log::warn!` and friends.
- Each host installs a sink before `Game::new` at `Info` by default
  (`engine::host::logging`): stderr on desktop and iOS, logcat with the
  matching priority on Android, the browser console (pages and engine Web
  Workers), and the libretro frontend's log interface, never its on-screen
  messages. One logger per process: one the game installed first is kept.
- `ReportError` stays the way to show an error to the player.
- `HostEffect` gains `SetFullscreen(bool)` and `SetCursorVisible(bool)`.
  Desktop uses borderless fullscreen; the browser enters on the next key or
  pointer press, since it requires a user gesture. Android, iOS (always
  fullscreen) and libretro (frontend-owned) ignore fullscreen; only desktop
  and browsers act on the cursor.
- Dependency set, by crate (only `log` is new since 0031):
  - `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
    feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
    (public through `WorkerMessage`), `postcard` (worker message encoding,
    private), `log` (public as `engine::log`), `puremp3` (non-wasm).
  - `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
  - `engine-glow`: `glow`.
  - `engine-native`, desktop, Android, and iOS: `winit`, `raw-window-handle`,
    `ringbuf`.
  - `engine-native`, desktop and iOS: `cpal`.
  - `engine-native`, desktop and Android: `glutin`, `glutin-winit`.
  - `engine-native`, desktop only: `gilrs`.
  - `engine-native`, Android only: winit's `android-native-activity` feature,
    `ndk` 0.9, `libc`, `jni-sys` 0.3; the NDK's `liblog` and `libOpenSLES`
    are linked directly.
  - `engine-native`, iOS only: `objc2` 0.5 and `libc`; the OpenGLES and
    QuartzCore system frameworks are linked directly.
  - `engine-wasm`: `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`,
    `web-sys`.
  - `engine-libretro`: `libretro-core` 1.0 from crates.io.
  - Examples and doc snippets: `serde` with `derive`; `quick-xml`.
  - Never: `macroquad` or `miniquad` as hard dependencies.
- The dependency policy is unchanged from 0018.

## Consequences

- `log` is the de facto Rust facade, so third-party crates a game uses log
  through the same sink. It is tiny and has no dependencies of its own.
- The engine's own diagnostics keep their host-specific paths (the
  rate-limited browser console, stderr) for now; moving them onto `log`
  is not required by any game.
- A game cannot learn that the player left fullscreen with Escape in the
  browser. Vsync, the window icon, the resizable flag, launch options and
  locale stay open under "Window and Display Host Effects" in
  `spec/backlog.md`.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
