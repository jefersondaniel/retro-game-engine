# 0042. Games set the texture upload and resident budgets

- Status: Accepted
- Date: 2026-10-31
- Supersedes: [0020](0020-per-frame-texture-upload-budget.md) and [0030](0030-gpu-palettes-atlases-and-large-images.md) (who sets the budgets only)

## Context

[ADR 0020](0020-per-frame-texture-upload-budget.md) paces texture uploads
with an 8 MiB per-frame budget and [ADR 0030](0030-gpu-palettes-atlases-and-large-images.md)
evicts least recently drawn textures beyond a 64 MiB resident budget. Both
were host policy that games could not change. The right numbers depend on
the game: a desktop game with large backgrounds wants more of both, a phone
game less memory, and any game wants fast uploads behind a loading screen,
where a slow frame is not seen.

## Decision

- `engine_core::TextureBudget` holds `upload_bytes_per_frame` and
  `resident_bytes`, counted in real bytes per format as before, with the
  previous values as defaults (`DEFAULT_UPLOAD_BYTES_PER_FRAME`,
  `DEFAULT_RESIDENT_BYTES`).
- `GameConfig::texture_budget` sets it at startup. `Renderer::texture_budget`
  and `Renderer::set_texture_budget` read and change it; a change applies
  from the next rendered frame.
- Every GL host (native, libretro, wasm) reads the renderer's budget each
  frame and builds its `engine-gl` `TextureResidencyPolicy` from it. The
  planner rules are unchanged: the first upload of a frame is always
  granted, and textures drawn this frame are never evicted.
- Hosts may not override the game's budget.

## Consequences

- Games tune memory and loading speed per target and per screen, and
  `RenderStats` (`deferred_texture_uploads`, `texture_uploads`,
  `resident_texture_bytes`) shows the effect.
- A game can set budgets that are wrong for a device, such as a large
  resident budget on a low-memory phone; the docs give per-platform advice,
  and the defaults stay safe for phones with 1 GB of memory.
- `engine-gl` keeps its own budget types; the defaults now live in
  `engine-core` so both crates agree.
