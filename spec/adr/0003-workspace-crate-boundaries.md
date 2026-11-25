# 0003. Workspace crate boundaries

- Status: Accepted; amended by [0099](0099-engine-files-maps-files-with-memmap2.md) (`engine-files` maps files for the native hosts)
- Date: 2026-10-29
- Origin: [0001](../archive/plans/0001-html5-bootstrap.md), [0008](../archive/plans/0008-renderer-quad-batching.md), [0027](../archive/plans/0027-shared-opengl-family-backend-foundation.md), [0036.01](../archive/plans/0036.01-shared-gl-executor.md), [0036.02](../archive/plans/0036.02-shared-software-audio.md)

## Context

Three hosts share most of their rendering and audio logic. Duplicating it per
host caused drift, and putting GL or OS handles into the core crate would leak
platform concerns into game-facing types.

## Decision

| Crate | Owns |
|---|---|
| `engine-core` | Game-facing API: `Game`, `Assets`, `Renderer`, `Audio`, input, loaders, and the doc-hidden `host` seam. Pure Rust. |
| `engine-gl` | Pure OpenGL-family planning: batching, vertex layout, shader sources, state commands, texture residency policy. No GL calls. |
| `engine-glow` | Shared `glow` execution of `engine-gl` plans for native and libretro. Driver objects stay here. |
| `engine-audio` | Device-independent software mixer and decoders used by native and libretro. |
| `engine-native`, `engine-wasm`, `engine-libretro` | Host runners: context/window, I/O, input sampling, audio output, lifecycle. |
| `engine` | Facade crate and the `run!` macro that selects the host per target. |

Backend-native handles (GL objects, WebGL/JS values, OS audio streams) never
leave the crate that created them.

## Consequences

- New rendering or audio behavior usually goes into a shared crate first, and
  hosts only adapt it.
- Pure planning crates can be unit-tested without a GPU. A test-only recorder
  checks command ordering.
- wasm uses `engine-gl` directly with WebGL, not `engine-glow`.
