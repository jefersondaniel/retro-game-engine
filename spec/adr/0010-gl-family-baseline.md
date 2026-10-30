# 0010. WebGL1/GLES2-compatible GL-family baseline

- Status: Superseded by 0026
- Date: 2026-10-29
- Origin: [0008](../archive/plans/0008-renderer-quad-batching.md), [0013.02](../archive/plans/0013.02-retained-textured-meshes.md), [0020](../archive/plans/0020-per-item-color-transform.md), [0027](../archive/plans/0027-shared-opengl-family-backend-foundation.md), [0027.02](../archive/plans/0027.02-engine-gl-capabilities-layout.md), [0027.03](../archive/plans/0027.03-gl-texture-residency-policy.md), [0036](../archive/plans/0036-libretro-platform.md), [0036.01](../archive/plans/0036.01-shared-gl-executor.md)

## Context

Libretro frontends and older browsers may only offer GLES2 or WebGL1. One
rendering path that works everywhere avoids behavior that depends on the
driver's capabilities.

## Decision

- Required baseline: dynamic vertex buffers with `u16` indexed triangles,
  compatible with WebGL1/GLES2. Shaders come in two dialects, `GlslEs100` and
  `Glsl120Compat`, covering WebGL1/2, GLES2/3, and desktop compatibility
  GL 2.1. Desktop core profiles are not required.
- Batches hold at most 4096 quads (`DEFAULT_MAX_QUADS_PER_BATCH`), with a
  1 MiB geometry span per batch. Mesh authoring uses `u32` indices that are
  validated down to backend `u16`.
- Texture repeat is done in the shader (nearest filter) rather than with
  sampler state, so behavior is the same on every GL variant.
- One resident texture per identity. Sampler state is draw state, and unused
  textures are kept for a short grace window. The policy lives in
  `engine-gl` as ordered actions, so hosts never pass GL handles in.
- Framebuffers are named by intent ("current drawable"), never assumed to be
  framebuffer `0`. A frame clears the whole physical surface before
  applying the content viewport and scissor.
- wasm requests WebGL2 first and keeps a deterministic WebGL1 proof path.

## Consequences

- Features that need newer GL (instancing, MRT, core-only shaders) have to be
  optional paths behind capabilities, never the default.
- Upload budgets, chunking, and real context-loss listeners in the browser
  are backlog items.
