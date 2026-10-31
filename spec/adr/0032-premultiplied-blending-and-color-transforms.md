# 0032. Premultiplied blending and palette-style color transforms

- Status: Accepted
- Date: 2026-10-31
- Amends: [0009](0009-retained-mode-renderer.md) (blend and color transform semantics)

## Context

The fixed shader wrote straight-alpha color, and `lower_blend` gave each mode
its own factors. Several modes ignored source alpha: the weighted modes
(`AlphaSrcDst`, `AddSrcDst`) scaled the destination by a constant for every
fragment, `Add1` added full RGB, and `Multiply` multiplied by RGB. A masked
sprite (transparent texels around a shape) drawn with any of them darkened or
lit its whole bounding rectangle. Translucent shadows, reflections, and
weighted effects are ordinary 2D techniques, so this was a defect rather than
a design choice. Engines that draw masked sprites with weighted blends either
discard transparent texels in the shader or blend premultiplied color.

Per-draw color effects had a fixed order (desaturate, multiply, add, invert)
and Rec.601 gray. Palette-style effects, the usual way 2D games flash, fade,
dim, and invert sprites without touching textures, are defined as `(color +
add) * mul` with inversion applied to the sampled color and with their own
gray weights, so they could not be expressed exactly.

## Decision

- The fixed shader writes premultiplied color: `(S.rgb * a * scale.rgb,
  a * scale.alpha)`, where `S` and `a` are the color after the color
  transform, and `scale` is a per-mode source scale uniform. No `discard`
  and no new shader variant.
- Every mode lowers to fixed-function state over that output, so every mode
  weights the source by `a`, and a texel with `a == 0` leaves the destination
  unchanged:
  - `Alpha`: `ONE, ONE_MINUS_SRC_ALPHA`.
  - `Add`: `ONE, ONE`. `Subtract`: the same with `FUNC_REVERSE_SUBTRACT`.
  - `Multiply`: `DST_COLOR, ONE_MINUS_SRC_ALPHA`, which is `D·S` where
    opaque.
  - `AlphaSrcDst { src, dst }`: `ONE, ONE_MINUS_SRC_ALPHA` with source scale
    `(src, 1 - dst)`, which is `S·src + D·dst` where opaque.
  - `None` disables blending and writes the premultiplied color.
- `BlendMode` is `None`, `Alpha`, `Add`, `Subtract`, `Multiply`, and
  `AlphaSrcDst`. `Add1`, `AddAlpha`, and `AddSrcDst` are removed: under the
  rule above they equal `Add` or `AlphaSrcDst`. A format's "add with the
  background halved" is `alpha_src_dst_u8(255, 128)`.
- Blending needs no constant blend color, so `BlendCommand` no longer
  carries one and hosts no longer call `glBlendColor`.
- `ColorTransform` applies, in order: desaturate toward the gray given by
  its `GrayscaleWeights` (Rec.601 by default; custom weights are
  non-negative and sum to 1), invert, multiply by `color_mod`, add, clamp.
  `color_mod` and the add are signed and unclamped. `(color + add) * mul`
  is `color_mod = mul` with an add of `add * mul`.
- The vertex grows from 14 to 16 floats: `a_color_fx` carries invert,
  desaturate, and the red and green weights (blue is the remainder).
- Sprites and meshes take an optional `local_transform(Transform2D)`,
  applied after the origin offset and before scale, flips, rotation, and
  position, and `Transform2D::shear` builds a shear. Shadows that lean,
  skewed backgrounds, and two-stage scale and flip need no hand-built mesh.
  This changes extraction only.

## Consequences

- Shadows (`alpha_src_dst_u8(0, 255 - darkness)` with a black color
  transform, or `Multiply`), reflections, and weighted effects work on masked
  sprites with no extra draw or shader branch.
- Partly transparent texels now fade every mode toward the destination,
  including `None`, which writes `S·a` instead of `S`. A sprite drawn with
  `None` over a transparent texel writes zero.
- Breaking for game code that used the removed modes; the migration is
  `Add1` and `AddAlpha` to `Add`, and `AddSrcDst` to `AlphaSrcDst`.
- Different `AlphaSrcDst` weights still split batches, because the source
  scale is a uniform.
- Inverting a tinted item now inverts before tinting: `ColorTransform::
  inverted()` with a `color_mod` gives `(1 - S) * mod`, not `1 - S * mod`.
- Vertex bandwidth grows by a seventh. The default per-batch geometry cap
  follows the layout, so a full 4096-quad batch still fits.
