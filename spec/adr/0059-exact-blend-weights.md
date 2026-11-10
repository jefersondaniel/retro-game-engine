# 0059. Exact blend weights

- Status: Accepted
- Date: 2026-11-09

## Context

`BlendMode::AlphaSrcDst` ([ADR 0032](0032-premultiplied-blending-and-color-transforms.md))
took its weights as `u8` in 255ths. Content that writes its weights in other
units cannot be expressed exactly: a source weight of 208 out of 256 (0.8125)
became 207/255 (0.8118). The shader multiplies the source by that weight before
the framebuffer rounds, so the difference flips the rounding of some colour
values. Drawn side by side with a renderer that scales the source by exactly
208/256, a translucent frame differed by one colour level on part of its pixels,
and matched pixel for pixel once the source weight was exact. The destination
weight goes through the source alpha the blend reads, which the framebuffer
stores as a byte either way, so it was not the cause, but one weight type serves
both.

Precedent: wgpu, and Bevy over it, take blend constants as floats
(`set_blend_constant(LinearRgba)`, used by bloom's `BlendFactor::Constant`; Bevy
`3cc7161f5`). Godot's canvas items (`CanvasItemMaterial::BlendMode`, Godot
`c51ff06`) and LÖVE (`renderstate.h`, LÖVE `def2451`) offer fixed modes and leave
weighted mixes to shaders or custom factors, with no weight type of their own.

## Decision

- `BlendMode::AlphaSrcDst { src: BlendWeight, dst: BlendWeight }`. A
  `BlendWeight` is an `f32` from `0.0` to `1.0`, kept as given. `BlendWeight::new`
  refuses a weight outside that range or not finite, and turns `-0.0` into `0.0`.
- `BlendWeight` is `Eq` and `Hash` by its bits, so `BlendMode` stays a batching
  key, as palette colours already are.
- `BlendMode::alpha_src_dst(src, dst)` builds the mode from two floats.
  `BlendMode::alpha_src_dst_u8(src, dst)` stays for 255ths, through the `const`
  `BlendWeight::from_u8`.
- Lowering is unchanged: source scale `(src, 1 - dst)` with `ONE,
  ONE_MINUS_SRC_ALPHA`, now with the weights' full precision.

## Consequences

- A format's weights in any unit keep their exact value up to `f32` precision;
  weights out of 256 are exact.
- Weights that are equal as numbers but written differently (`0.5` and
  `from_u8(128)`, which is 128/255) are different modes and split batches, as
  different `u8` weights did.
- Code matching the variant's fields reads `BlendWeight` instead of `u8`.
  Weights above `1.0` stay out of range, as they were with `u8`.
