# 0018. External dependency set and policy

- Status: Superseded by [0023](0023-external-dependencies.md)
- Date: 2026-10-29
- Origin: [0001](../archive/plans/0001-html5-bootstrap.md), [0006](../archive/plans/0006-text-hud-ttf-wasm.md), [0010](../archive/plans/0010-readable-api-ergonomics.md), [0011](../archive/plans/0011-centralized-resource-stores.md), [0015](../archive/plans/0015-custom-loaders-and-kenney-atlas-example.md), [0028](../archive/plans/0028-native-desktop-runtime.md)–[0030](../archive/plans/0030-native-desktop-controller-input.md), [0036.05](../archive/plans/0036.05-libretro-core-release.md)

## Context

Dependencies are hard to remove once they are part of public types or host
behavior. Each one also has to build on its target set without dragging
platform code into the core.

## Decision

Current set, by crate:

- `engine-core`: `anyhow`, `thiserror`, `glam` (public), `thunderdome`,
  `fontdue`, `hound`, `image` (PNG/JPEG), `puremp3` (non-wasm).
- `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
- `engine-glow`: `glow`.
- `engine-native`: `winit`, `glutin`, `glutin-winit`, `raw-window-handle`,
  `cpal`, `ringbuf`, `gilrs`.
- `engine-wasm`: `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys`.
- `engine-libretro`: `libretro-core` 1.0 from crates.io.
- Examples only: `quick-xml` (custom-loader example).
- Never: `macroquad` or `miniquad` as hard dependencies.

Policy: the assistant may add, replace, or remove a dependency on its own
judgment. It records the reason by writing an ADR that supersedes this one,
and calls the change out in the PR description. Prefer pure-Rust crates, put
platform crates only in their host crate behind target `cfg`s, and never use
Git or absolute-path dependencies in a release.

## Consequences

- The dependency list is reviewable in one place.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
