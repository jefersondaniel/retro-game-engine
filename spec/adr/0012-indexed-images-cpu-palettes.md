# 0012. Indexed images become CPU-converted palette variants

- Status: Superseded by [0030](0030-gpu-palettes-atlases-and-large-images.md)
- Date: 2026-10-29
- Origin: [0013](../archive/plans/0013-renderer-indexed-images-and-meshes.md), [0013.01](../archive/plans/0013.01-indexed-image-palette-variants.md)

## Context

Retro assets (M.U.G.E.N SFF, PCX) use 8-bit indices plus palettes, and
fighters swap palettes per player. Palette lookup in a shader would need
extra texture units and different paths on WebGL1.

## Decision

- Indexed-to-RGBA conversion is CPU-only. There is no palette shader.
- `IndexedImage` is not drawable. `Renderer::palette_variant(source, palette,
  MaskPolicy)` produces a drawable `PaletteVariant`, which is a
  `SpriteSource` and mesh source like any image.
- `Palette` holds 1..=256 `Color`s. An unmasked index outside the palette is
  rejected. `MaskPolicy` makes transparency explicit (opaque, or index zero
  transparent).
- Variants are deduplicated by (source, palette, mask). Since copied handles
  are aliases, `update_palette_variant` changes every alias.
- Indexed images are created in memory from parsed data. There is no
  built-in file-format loader.

## Consequences

- Palette swaps cost a CPU conversion and an upload, which is fine at
  retro sizes and the same on every host.
- Per-frame palette animation would need a new decision.
