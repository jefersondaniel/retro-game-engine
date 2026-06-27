+++
title = "Blending And Clipping"
+++

Blend modes are renderer-level primitives: none, alpha, additive, subtractive,
multiply, full-add, add-alpha, and custom source/destination weights. Helpers
can translate game-specific blend syntax onto these generic modes.

`ColorTransform` handles common per-item effects such as flashes, grayscale,
and inversion. It is separate from `color_mod`: modulation multiplies the source
while color transforms alter the sampled output.

Clips can be item-local, item screen-space, layer-space, or layer screen-space.
Clip rectangles validate finite coordinates and positive size. Rotated clips
use conservative axis-aligned scissors and may overdraw inside that rectangle.

`blend-clip` demonstrates blend modes, clipping, and color transforms.
