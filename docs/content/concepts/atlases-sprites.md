+++
title = "Atlases And Sprites"
+++

An `Atlas` is a spritesheet view over an `Image`. An `AtlasRegion` records a
source rectangle in image pixels. Regions can be created before the source image
is ready; the renderer validates them when the image arrives and failed regions
draw nothing with stable diagnostics.

Sprites are retained items created from `SpriteSource::Image`,
`SpriteSource::AtlasRegion`, or `SpriteSource::PaletteVariant`. The source kind
does not create different item APIs: transforms, blend modes, clips, z-order,
and lifecycle all use `SpriteInit` and `SpriteMutation`.

Use explicit `flip_h` and `flip_v` for facing. Negative scale remains transform
math, but examples use direct flip fields because that reads like game intent.

`sprite-animation` cycles atlas regions. `bouncing-sprite` uses an image-backed
sprite with input and audio.
