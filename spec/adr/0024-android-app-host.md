# 0024. One `Game` implementation also runs as an Android app

- Status: Superseded by 0027
- Date: 2026-10-30
- Supersedes: [0002](0002-three-hosts-one-game.md)

## Context

ADR 0002 limited hosts to native desktop, web, and libretro after standalone
mobile runners were cancelled (plan 0037). Low-end Android phones with
tile-based GPUs are now a target for measuring and shipping games, and the
browser and RetroArch paths each add a layer (WebGL, a frontend) between the
game and the device. The desktop host already runs on winit, glutin, glow, and
cpal, all of which support Android, so an app host costs platform seams, not a
new runtime.

## Decision

- Supported hosts: native desktop (Windows/macOS/Linux), Android apps, web
  (wasm32 in the browser), and libretro. iOS stays out of scope.
- Android is part of `engine-native`, not a separate crate: desktop and Android
  share the winit/glutin/glow/cpal runtime in `engine-native/src/app`, and
  Android-only services (activity entry, logcat, APK assets, app-private
  storage) stay behind `target_os = "android"` there.
- Games launch the same way everywhere: `engine::run!(MyGame)`. With the
  `native` feature on Android it exports the `android_main` that
  `NativeActivity` calls; the game crate builds as a `cdylib`.
- Android apps are `NativeActivity` APKs with no Java code, API 26 (Android
  8.0) or newer, built by `scripts/android/build_apk.sh`. Workspace-relative
  asset paths resolve inside the APK `assets/` directory.
- Lifecycle: a pause drops the window surface and keeps the GL context, so GPU
  resources survive; the audio stream pauses. The process exits when the game
  stops, because winit allows one event loop per process.
- Apps run full screen in sticky immersive mode: the host hides the status
  and navigation bars and re-applies that on resume and focus gain.
- Back and Menu keys map to `SystemButton::Back` and `SystemButton::Menu`; the
  game decides what they do.
- The rest of 0002 is unchanged: `Game` (`config`, `loaders`, `new`, `frame`,
  optional `on_graphics_reset`), internal `HostAdapter`, no platform `cfg`s in
  game code, and every framework change must work on every host.

## Consequences

- Every feature must fit four hosts. Android adds GLES2/GLES3 drivers on real
  tiled GPUs, which libretro covered only through Mesa so far.
- Games that need touch controls or an Android exit path must handle the
  pointer and `SystemButton::Back` themselves.
- Deferred: per-device controllers and analog sticks, multi-touch, GL context
  loss on resume, release signing and app bundles, and device CI. See
  "Android App Host Follow-ups" in `spec/backlog.md`.
