# Roadmap

This file records product direction and what to work on next. It does not
override [`principles.md`](principles.md) or the [ADRs](adr/README.md). The
deferred work it draws from is listed in [`backlog.md`](backlog.md). Plan ids
such as `0036` refer to the archive in `archive/plans/`.

## Current Baseline (2026-10-30)

All five hosts run the same `Game` implementation:

- **Native desktop** (PR #1): window and GL rendering, filesystem loading,
  keyboard and pointer input, `gilrs` controllers, and `cpal` audio output.
  Linux and macOS run natively; Windows builds are verified under Wine and
  unit-tested on a Windows CI runner.
- **Web (wasm)** (PR #1): WebGL rendering with DPR handling, browser loading,
  WebAudio with streamed media, keyboard, pointer, and gamepads, plus
  console diagnostics.
- **Libretro** (PR #2): GL 2.1 compatibility and GLES2/GLES3 rendering,
  RetroPad input, shared software audio, and logical geometry scaled by the
  frontend.
- **Android apps** (branch `feat/android`, [ADR 0024](adr/0024-android-app-host.md)):
  NativeActivity APKs built from the native desktop runtime, with GLES3/GLES2
  rendering, OpenSL ES output, APK assets, touch as the pointer, one slot per
  gamepad with sticks and hot-plug ([ADR 0054](adr/0054-android-input-without-winit.md)), and pause/resume that keeps the GL context. Android 5.1 (API 22)
  or newer ([ADR 0031](adr/0031-android-api-22-and-opensl-es.md)).
- **iOS apps** (branch `feat/apple-hosts`, [ADR 0027](adr/0027-ios-app-host.md)):
  app bundles built from the same runtime, with EAGL GLES3/GLES2 rendering,
  Core Audio output, bundle assets, touch as the pointer, and
  background/foreground that keeps the GL context. iOS 15+, so an iPhone 8
  runs it; verified in the Simulator, not yet on a device.

The framework has retained sprites, sprite sheets, atlases, palette variants, textured meshes,
TTF and bitmap text, blend modes, clipping, color transforms, a logical
viewport with projection modes, store-backed handles, custom loaders, and
direct-call audio with loop regions and pause/resume. Shared execution lives in
`engine-gl`, `engine-glow`, and `engine-audio`. The Zola docs site has
tutorials, concepts, a wasm example gallery, and a game-facing reference.

Plan `0037` cancelled mobile app runners; ADR 0024 reverses that for Android
and ADR 0027 for iOS.

## Near-Term Order

1. **Clean up the codebase** (branch `chore/refactor`). Split the source files
   that are past the size guideline in `AGENTS.md`:
   `engine-native/src/app/runtime.rs` (about 1,170 lines),
   `engine-core/src/tests.rs` (1,384), and `engine-gl/src/residency.rs` (825).
   Remove deprecated helpers that only tests still use. There are no
   behavior changes, and every host must stay green.
2. **Harden the runtime on the existing hosts.** Take these backlog items in
   order of risk to real games:
   - ~~Texture upload budgeting~~: done ([ADR 0020](adr/0020-per-frame-texture-upload-budget.md));
   - ~~Wasm WebGL context loss and restore~~: done;
   - ~~Wasm decode stalls~~: bursts are budgeted and built-in images decode
     in Web Workers ([ADR 0022](adr/0022-threading-and-workers.md)); other
     large single assets stay in the backlog;
   - ~~Palette Variant Memory Footprint spike~~: done; indexed images draw
     with a GPU palette lookup, oversized images draw as tiles, and textures
     stay under a resident byte budget
     ([ADR 0030](adr/0030-gpu-palettes-atlases-and-large-images.md)); images
     get their own texture unless the game packs them into an `Atlas`
     ([ADR 0043](adr/0043-explicit-atlases.md));
   - ~~Retained Mesh Extraction Allocation~~: done; extracted meshes share
     their item's geometry.
3. **Strengthen runtime evidence.** Runtime Device Evidence, Browser Audio
   Automation Coverage, and Host Conformance Coverage turn "compiles and
   passes deterministic tests" into "observed working on each host".
4. **Choose the next product goal.** The engine is general-purpose; it is not
   aimed at any one game or format, such as M.U.G.E.N. Candidates, pending a
   decision from the user:
   - general gameplay helpers (collision, tilemaps, cameras): Gameplay and
     World Helpers;
   - first-release hardening: the host-author reference (versioning and
     crates.io publishing are done, ADR 0102).

Before the first public launch, also finish the backlog entries marked
`Open (v1)`: removing the deprecated handle `id()` methods. Runtime
input bindings are done ([ADR 0036](adr/0036-input-events-raw-devices-and-runtime-bindings.md));
games save them through `ctx.storage`. Persistent
game storage ([ADR 0021](adr/0021-persistent-game-storage.md)) and background
workers with off-main-thread image decoding
([ADR 0022](adr/0022-threading-and-workers.md)) are done.

Everything else in the backlog is deferred and not a prerequisite for the
items above.

## Evidence Required for Platform Readiness

Compilation and deterministic tests establish API and behavior seams. They do
not prove visible or audible behavior. Browser checks prove only the paths they
actually exercise. Native window and audio output, and libretro frontends, need
their own runtime verification. Every PR should say, for each host, whether it
was run, only compiled, or not available, and should name any residual risks.

New host or frontend work must check the principles and ADRs, guide Appendix B,
applicable patterns, and the existing host runners. It must name which backlog
entries it consumes.

## Keeping This Current

Update this file when a change finishes an item above or shifts the order.
Update `backlog.md` in the same change when an item is consumed, narrowed, or
newly deferred.
