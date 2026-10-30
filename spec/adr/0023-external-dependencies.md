# 0023. External dependency set and policy (serde and postcard)

- Status: Superseded by 0025
- Date: 2026-10-29
- Supersedes: [0018](0018-external-dependencies.md)

## Context

Workers ([ADR 0022](0022-threading-and-workers.md)) move messages between
separate wasm instances, so messages need one encoding that game types can opt
into without hand-written code. `serde` is the ecosystem's standard derive;
`postcard` is a small, compact, `no_std`-friendly serde format with no
platform code.

## Decision

Current set, by crate:

- `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
  feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
  (public through `WorkerMessage`), `postcard` (worker message encoding,
  private), `puremp3` (non-wasm).
- `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
- `engine-glow`: `glow`.
- `engine-native`: `winit`, `glutin`, `glutin-winit`, `raw-window-handle`,
  `cpal`, `ringbuf`, `gilrs`.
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

- Game crates add `serde` with `derive` to define worker messages; glam
  vectors work in them directly.
- The postcard format is internal: it never persists and both sides of a
  message always run the same build, so it can change without migration.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is
  superseded.
