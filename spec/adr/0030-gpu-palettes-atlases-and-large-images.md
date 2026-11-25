# 0030. Indexed images draw with a GPU palette lookup, from atlases or tiles

- Status: Superseded by [0042](0042-game-set-texture-budgets.md) (who sets the resident budget only) and [0043](0043-explicit-atlases.md) (where indexed images are placed); amended by [0091](0091-indexed-images-from-a-lent-buffer-with-a-known-largest-index.md) (a caller may give the largest index); the rest stands; amended by [0096](0096-an-indexed-image-takes-its-palette-where-it-is-drawn.md) (the lookup is where the image is drawn, which may be the CPU)
- Date: 2026-10-30
- Supersedes: [0012](0012-indexed-images-cpu-palettes.md)

## Context

ADR 0012 converted every palette variant to RGBA8 on the CPU and kept that
RGBA as a CPU mirror. Measured on three low-end Android GPUs (Mali-450 Utgard,
Mali-T720, Adreno 308) with a real 281-sprite character, this cost 100 MiB of
RGBA per palette on each of the CPU and GPU, 1.5 s of conversion per palette,
and a draw call per sprite; images larger than the GPU's maximum texture size
were rejected. A palette lookup in the shader drew identical pixels on all
three GPUs, including fp16-only Utgard, for 15 to 50% more fragment time
([measurements](../references/indexed-sprite-measurements.md)).

## Decision

- An `IndexedImage` is uploaded as an 8-bit index texture: `LUMINANCE` on
  GLES2, WebGL1, and compatibility GL; `R8` on core-profile GL. There is no
  CPU RGBA conversion and no RGBA mirror; a graphics reset rebuilds from the
  indices and palettes.
- A `PaletteVariant` is an indexed image plus one row of a renderer-owned
  palette page (256 x 256 RGBA8, one 256-entry row per distinct palette and
  `MaskPolicy`). Each vertex carries its palette row, so sprites with
  different palettes share a draw. `update_palette_variant` rewrites the row
  between frames; a row is never rewritten while a frame draws with it.
- `palette_variant` still rejects an unmasked index outside the palette,
  checked against the image's largest index instead of during a conversion.
- Indexed images no larger than 512 on either side are packed into
  renderer-managed index atlas pages (2048 x 2048, or the maximum texture size
  if smaller). Larger ones get their own texture.
- Images and indexed images larger than the maximum texture size are drawn as
  tiles no larger than it. Meshes cannot use such images.
- Textures stay resident under a byte budget per host and the least recently
  drawn ones are evicted first, instead of after two unused frames. Like the
  upload budget ([ADR 0020](0020-per-frame-texture-upload-budget.md)), it is
  host policy, not game API, and both count real bytes per format.
- Every host takes the GPU path; hosts choose only the index texture format
  and shader dialect from the context. Fragment `highp` is used only for
  repeating texture coordinates.

## Consequences

- Indexed sprites cost a quarter of the texture memory and upload time,
  palette swaps and palette animation upload one 256 KiB page instead of
  reconverting images, and characters batch into a few draws.
- Each indexed draw does a second, dependent texture fetch.
- Atlas pages are freed only when all their images are unloaded; compaction
  is deferred (backlog: Index Atlas Compaction).
