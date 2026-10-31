# 0041. Oversized mesh images warn, and only the game shrinks images

- Status: Accepted
- Date: 2026-10-31

## Context

[ADR 0030](0030-gpu-palettes-atlases-and-large-images.md) draws images larger
than the GPU's maximum texture size as tiles, but a mesh cannot use tiles:
its triangles can cross tile edges at any angle. Such a mesh drew nothing,
silently, so a background that worked on a desktop (16384-pixel textures)
vanished on an older phone (4096) with no clue why. Godot clamped oversized
textures with a warning in its 3.x GLES2 renderer and shrinks them at import
time in 4.x (`process/size_limit`); shrinking on the engine's own initiative
loses detail on some devices and not others, which a game should decide.

## Decision

- A mesh whose source is larger than the maximum texture size still draws
  nothing, and the renderer logs one `warn` for that mesh naming the image
  size and the limit. Changing the mesh's source clears the warning.
- The engine never shrinks images by itself. Games shrink explicitly with
  `ImageData::shrunk_to_fit(max_side, ShrinkFilter)` (`Average`, an
  area-weighted box filter over premultiplied alpha, or `Nearest`) and
  `IndexedImageData::shrunk_to_fit(max_side)` (always nearest). Both keep
  the aspect ratio and return an image that already fits without copying.
- The docs teach three ways around the limit, in order: ship smaller
  pictures, split the picture across meshes, or shrink at load time with
  `renderer.max_texture_size()`.

## Consequences

- A missing mesh now explains itself in the log on every host.
- Games that want large mesh pictures on weak devices pay a one-time CPU
  shrink on a loading screen and choose the quality trade-off themselves.
- Drawing meshes over tiled images, by clipping triangles against the tile
  grid in texture space, stays possible later without changing this API.
