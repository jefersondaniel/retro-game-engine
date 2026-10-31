# 0033. Texture prewarm requests within the upload budget

- Status: Accepted
- Date: 2026-10-31

## Context

Under [ADR 0020](0020-per-frame-texture-upload-budget.md) a texture uploads
the first time it is drawn, and a draw whose upload does not fit the frame's
budget is skipped for that frame. That is fine for scenery fading in, but
wrong for content that must appear on the exact frame it is first used, such
as an action frame in a timed game. Games had no way to upload ahead of use,
and no way to learn the GPU's maximum texture size or how much texture memory
was resident.

## Decision

- `Renderer::prewarm(&SpriteSource)` asks the next render to upload, and mark
  as recently used, every texture a draw of that source would sample (image,
  index atlas page, palette page, or each tile of an oversized image),
  without drawing. Requests last one render; a loading screen repeats them.
- Prewarm uses go through the same per-frame upload budget, after the
  frame's real draws, so prewarming never delays a visible draw. The budget
  stays host-owned and is not game-configurable.
- `RenderStats::deferred_texture_uploads` counts deferred prewarm uploads
  too: when it is 0, everything drawn or prewarmed in that render is
  resident. `RenderStats::resident_texture_bytes` reports resident texture
  memory, and `Renderer::max_texture_size()` the GPU's limit.
- Extraction emits prewarm requests as zero-area quads after every real
  primitive, one per distinct upload, so hosts need no separate path.

## Consequences

- A game can guarantee first-frame draws by prewarming during a loading
  screen until no uploads are deferred.
- Prewarming more than the resident budget (ADR 0030, 64 MiB by default)
  evicts textures prewarmed earlier; keep a working set within it.
- Prewarm quads can add a draw call per distinct texture in frames that
  request them; they rasterize nothing.
