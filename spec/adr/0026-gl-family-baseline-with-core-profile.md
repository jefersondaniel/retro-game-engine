# 0026. GL-family baseline with a core-profile dialect for macOS

- Status: Accepted
- Date: 2026-10-30
- Supersedes: [0010](0010-gl-family-baseline.md)

## Context

ADR 0010 fixed two shader dialects and left desktop core profiles out. On
macOS, CGL offers only a legacy 2.1 profile or core profiles, and glutin
always selects the newest one (4.1 core), whatever version the context
attributes ask for. The native desktop host therefore could not render on
macOS at all: the renderer rejected every context it got there.

## Decision

- Required baseline is unchanged: dynamic vertex buffers with `u16` indexed
  triangles, compatible with WebGL1/GLES2.
- Shaders come in three hand-written dialects implementing one contract:
  `GlslEs100` (WebGL1/2, GLES2/3), `Glsl120Compat` (desktop compatibility
  GL 2.1), and `Glsl150Core` (desktop core profile 3.2+). Their color math
  must stay line-for-line identical; a test compares them.
- The native host requests a 3.2 core context on macOS
  (`LibretroGlContext::OpenGlCore`) and compatibility 2.1 on Windows and
  Linux. A core context handed over where compatibility was requested is
  still rejected.
- Core profiles have no default vertex array object, so `engine-glow` owns one
  VAO there and binds it before buffers and attribute state. Other profiles
  keep the default VAO.
- Unchanged from 0010: batches hold at most 4096 quads with a 1 MiB geometry
  span; mesh `u32` indices are validated down to `u16`; texture repeat is done
  in the shader; one resident texture per identity with policy in `engine-gl`;
  framebuffers are named by intent and the whole surface is cleared before the
  content viewport; wasm requests WebGL2 first and keeps a WebGL1 path.

## Consequences

- macOS renders through the same planner and executor as every other host.
- A shader change now touches three sources. The dialect test catches drift
  in the color pipeline but not in new features.
- The libretro host still never requests a core context; frontends that only
  offer one remain unsupported there (see Additional Libretro Frontends and
  Transports in `spec/backlog.md`).
- Features that need newer GL (instancing, MRT) still have to be optional
  paths behind capabilities, never the default.
