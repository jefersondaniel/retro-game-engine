# 0002. One `Game` implementation runs on native, wasm, and libretro

- Status: Superseded by 0024
- Date: 2026-10-29
- Origin: [0001](../archive/plans/0001-html5-bootstrap.md), [0028](../archive/plans/0028-native-desktop-runtime.md), [0036](../archive/plans/0036-libretro-platform.md), [0037](../archive/plans/0037-remove-mobile-platform.md)

## Context

The engine exists to let one retro 2D game ship as a desktop app, a browser
build, and a libretro core without forking game logic. Standalone Android/iOS
runners were planned and then cancelled.

## Decision

- Supported hosts: native desktop (Windows/macOS/Linux), web (wasm32 in the
  browser), and libretro. Mobile app runners are out of scope. GLES and ARM
  are still supported through libretro frontends.
- A game implements `Game` (`config`, `loaders`, `new`, `frame`, optional
  `on_graphics_reset`) and is launched with `engine::run!(MyGame)`, which picks
  the host shim for the target.
- `HostAdapter` is internal. Game code never implements it, never imports host
  types, and contains no platform `cfg`s.
- Any framework or host change must compile and behave correctly on all three
  hosts. Examples are platform-neutral crates, wrapped by thin per-host
  packaging (`examples/wasm/`, `examples/libretro/`).

## Consequences

- Each feature has to fit the weakest host: WebGL1/GLES2 graphics, a
  synchronous libretro load pump, and browser audio unlock.
- Host-specific behavior goes behind host crates and the `engine_core::host`
  seam, never into game-facing APIs.
- Verification has to say which hosts were actually exercised at runtime, not
  just compiled.
