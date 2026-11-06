# 0056. A layer color can grey and invert, folded into each item's own

- Status: Proposed
- Date: 2026-11-06

## Context

ADR 0051 made `LayerColor` a multiply and an add, folded into the vertex
colors, and left greying and inverting a whole layer to the backlog (Whole-Layer
Desaturate and Invert), on the reasoning that both would have to run after each
item's math in the fragment shader.

A game now needs them on a whole layer for as long as an effect lasts: a stage
background that flashes negative or goes grey while a special move plays, with
hundreds of still items on it that are never touched otherwise. Setting
`ColorTransform` on each of them on every change rebuilds the layer (ADR 0044)
and costs one update per item.

Precedent: Godot greys or inverts a canvas item through a material's shader, and
`CanvasModulate` only multiplies (b251066). LÖVE does it with a shader set for
the draws (ef388d4). Bevy has `ColorGrading` for a camera's whole image
(ae61521). None has a built-in per-layer grey or invert; this engine has no
user shaders, and its items already grey and invert with `ColorTransform`.

## Decision

- `LayerColor` gains `.with_invert()`, `.desaturate(amount)` and
  `.with_grayscale_weights(weights)`, with `is_inverted`, `desaturate_amount`
  and `grayscale_weights`, as `ColorTransform` names them. `needs_color_effects`
  says whether a layer color needs the color effects program.
- The layer's grey and inversion apply to the sampled color, folded into the
  item's own in the vertex shader (`u_layer_fx`): the item is greyed by
  `1 - (1 - item) * (1 - layer)`, with the layer's weights when the layer
  greys, and inverted when either inverts. Then come the item's `color_mod` and
  add, and the layer's multiply and add. The fragment shader doesn't change.
- A layer that greys or inverts draws with the color effects program, as a
  layer that adds already does (`Batch::program`).
- `extract_render_primitives_into` bakes the same fold into each primitive.

## Consequences

- Greying or inverting a layer costs a uniform, like the rest of `LayerColor`,
  and the color effects math on its pixels while it is on.
- The order differs from greying the finished color: the layer greys the sample,
  before the item's `color_mod` and add. For items without their own color
  effect the result is the same. Two inversions, the item's and the layer's,
  don't cancel.
- An item that greys with other weights than the layer's uses the layer's while
  the layer greys.
