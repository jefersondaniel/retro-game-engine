+++
title = "Layers, Z-Order, And Transforms"
+++

Layers provide coarse ordering and shared transforms. Items provide fine
ordering inside a layer. The complete draw key is layer priority, item `z`, and
insertion order; higher priority and higher z draw later.

Use world layers for camera-like movement and HUD layers for fixed overlays.
The renderer does not own a camera object. Game/helper code computes
`Transform2D` values and applies them with `set_layer_transform`.

Layer clips apply to every item in a layer. Item clips apply only to that item.
Both resolve to conservative screen-space scissors during extraction.

`platform-scene` demonstrates scrolling world layers, resident and streamed
audio controls, and a fixed HUD layer.
