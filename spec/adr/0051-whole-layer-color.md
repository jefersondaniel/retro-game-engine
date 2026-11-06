# 0051. A whole-layer color is a uniform folded in the vertex shader

- Status: Accepted
- Date: 2026-11-03

## Context

Changing the color of everything on a layer meant updating every item, which
rebuilds the layer (ADR 0044), while `set_layer_transform` costs one uniform.
A screen overlay is no substitute: a quad over the frame dims additive glows
and what is behind them together, so the effect has to reach each item as it
is drawn (issue #29). Games also fade to white, which a multiply cannot do.

Godot multiplies a whole canvas by one color in its fragment shader
(`canvas_modulation`, `drivers/gles3/shaders/canvas.glsl`, `CanvasModulate`)
and folds `CanvasItem.modulate` into each item on the CPU
(`final_modulate`, `servers/rendering/renderer_canvas_cull.cpp`), at b251066;
its `CanvasLayer` has no modulate. LÖVE keeps its current color in a uniform
and multiplies it in the vertex shader (`ConstantColor`,
`src/modules/graphics/Shader.cpp`, ef388d4). Bevy has a color per `Sprite` and
`ColorGrading` for a whole camera's image, and nothing per layer (ae61521).
All of them multiply; none adds.

## Decision

- `Renderer::set_layer_color(layer, LayerColor)`. `LayerColor` holds a
  `multiply` and an RGB `add`, with intent constructors `identity`, `tint`,
  `opacity` and `fade_to`, and builders `.multiply` and `.add`. It is a value
  of its own rather than `ColorTransform`, because it does not desaturate or
  invert.
- The result is `(item color * multiply) + add`, applied after the item's
  `ColorTransform` and `color_mod`, before the clamp and blend. It behaves as
  if every item's `color_mod` and add had changed. The add goes beyond the
  precedent above because fades to white and to other colors need it.
- Hosts apply it in the vertex shader (`u_layer_multiply`, `u_layer_add`),
  following LÖVE: `(x * mul + add) * layer_mul + layer_add` is linear in `x`,
  so it folds into the existing varyings, and the fragment shaders do not
  change. A run carries the current color (`RenderRun::color`), and it is in
  no `RunStamp`: recoloring rebuilds nothing, uploads nothing, and also holds
  for runs that bake their transform.
- A layer that adds draws with the existing `color_effects` program, chosen
  per batch at submission (`Batch::program`), because plain programs have no
  add varying. No new shader variant.
- `extract_render_primitives_into`, which has no per-run uniform, bakes the
  color into each primitive's `color_mod` and add.

## Consequences

- A screen fade costs a few uniforms per layer, and a multiply adds no
  per-pixel work on the GLES2 and WebGL1 baseline. A layer that adds pays for
  the color effects math on all its pixels while the add is not zero.
- The item's color is not clamped before the layer applies, because the two
  fold into one step. An item brighter than white stays bright a little longer
  during a fade.
- Items fade individually: `opacity` is not group opacity, and overlaps show
  through. Fading a layer as one picture needs an offscreen pass.
- A layer cannot desaturate or invert: folding those needs per-pixel math on
  every draw (backlog: Whole-Layer Desaturate and Invert). ADR 0056 later
  folds them into each item's own instead.
- The clear color is on no layer, so a whole-screen fade sets it as well.
