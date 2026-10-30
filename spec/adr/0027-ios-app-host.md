# 0027. One `Game` implementation also runs as an iOS app

- Status: Accepted
- Date: 2026-10-30
- Supersedes: [0024](0024-android-app-host.md)

## Context

ADR 0024 added Android apps and kept iOS out of scope. The same reasons now
apply to iPhones: low-end devices with tile-based GPUs (the first target is an
iPhone 8, A11, iOS 16 at most) are worth running directly rather than through a
browser. winit and cpal support iOS, but glutin has no iOS backend, and Apple
deprecated OpenGL ES in iOS 12 without removing it. Metal would be a second
renderer, against the one GL-family baseline in
[ADR 0026](0026-gl-family-baseline-with-core-profile.md).

## Decision

- Supported hosts: native desktop (Windows/macOS/Linux), Android apps, iOS
  apps, web (wasm32 in the browser), and libretro.
- iOS is part of `engine-native`, like Android: it shares the
  winit/glow/cpal runtime in `engine-native/src/app`, and iOS-only pieces stay
  behind `target_os = "ios"` there.
- Rendering uses OpenGL ES through EAGL, owned by the host: an `EAGLContext`
  (ES 3.0, falling back to ES 2.0), a `CAEAGLLayer` on winit's `UIView`, and an
  engine-owned framebuffer presented with `presentRenderbuffer:`. The renderer
  is the same GLES2-baseline one; there is no Metal path.
- Games launch the same way everywhere: with the `native` feature,
  `engine::run!(MyGame)` produces the desktop `main`, which UIKit runs as the
  app's executable.
- iOS apps are `.app` bundles with no Xcode project, for iOS 15.0 or newer
  (arm64 devices and the arm64 Simulator), built by `scripts/ios/build_app.sh`.
  Workspace-relative asset paths resolve inside the bundle.
- Lifecycle: going to the background drops nothing; the host stops frames,
  pauses audio, and finishes pending GL work, and on return re-attaches the
  layer storage. When the game stops (quit request or error) the host drops the
  runtime, so saved data and workers finish, then ends the process, because
  UIKit's main loop never returns to `main`.
- Apps run full screen, with the status bar and home indicator hidden.
- The first finger is the pointer, as on Android. Controllers are not read yet.
- The rest of 0024 is unchanged: Android packaging and policies, `Game`
  (`config`, `loaders`, `new`, `frame`, optional `on_graphics_reset`), internal
  `HostAdapter`, no platform `cfg`s in game code, and every framework change
  must work on every host.

## Consequences

- Every feature must fit five hosts. iOS adds Apple's GLES driver on PowerVR-
  derived Apple GPUs, which is deprecated and may be removed in a future iOS;
  a Metal backend would then need its own ADR.
- Apple's guidelines discourage apps that quit themselves. A game shipped on
  the App Store should not offer a quit action there; the host still honors
  `HostEffect::RequestQuit` by ending the process.
- Physical devices need a signing identity and a provisioning profile; the
  Simulator needs neither.
- Deferred: GameController input, multi-touch, signing and provisioning for
  devices and the App Store, icons, and device CI. See "iOS App Host
  Follow-ups" in `spec/backlog.md`.
