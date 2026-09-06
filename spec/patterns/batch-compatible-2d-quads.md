---
id: batch-compatible-2d-quads
applies_to: [framework, host-runner]
related: [split-large-source-files]
---

# Pattern: Batch Compatible 2D Quads

**Do.** Convert basic 2D work into a shared ordered geometry stream, then batch each contiguous compatible run into one backend draw submission whenever possible.

**Avoid.** Rendering one draw call per sprite, atlas region, glyph, or simple shape when adjacent elements already share texture/sampler, pipeline, blend, clip, render target, transform/projection, and compatible uniforms.

**Why.** Basic 2D scenes are usually many small quads. Per-element draw calls turn ordinary HUD labels, tile strips, sprite groups, and particle-like effects into avoidable CPU/GPU submission overhead; run batching keeps the retained model simple while making common one-texture cases draw as one call.

**When it applies.** Any renderer, host-runner, or plan touching `RenderQuad`, sprites, atlas regions, glyph atlases, simple shapes, WebGL/native/mobile/libretro draw submission, draw ordering, clipping, materials, filters, or render targets.

**Origins.** Surfaced after `0007-ttf-rendering-quality`: text quality work left wasm drawing each glyph quad separately even when all glyphs shared a glyph atlas page; follow-up research showed the same rule applies to generic sprites and rects.

**Notes.** Preserve sorted draw order: batch only contiguous compatible runs unless a later plan explicitly changes ordering semantics. Macroquad appends textured/shaped geometry and breaks batches on texture, pipeline, clip, viewport, model, render pass, uniforms, draw mode, or capacity. Godot normalizes sprites, texture rects, tile regions, and glyphs into canvas rect commands, then batches by texture/sampler/material/clip/blend/MSDF/LCD state and draws instanced quads. For this engine, `source_rect`, position, size, item id, and glyph character should become vertex data, not batch keys; texture identity, filter, pipeline, blend, clip, render target, projection, and uniform state are batch keys unless moved into vertex attributes.
