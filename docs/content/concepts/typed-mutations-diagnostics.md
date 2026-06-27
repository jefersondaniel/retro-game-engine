+++
title = "Typed Mutations And Diagnostics"
+++

Retained items are updated through typed mutation builders:
`SpriteMutation`, `MeshMutation`, and `TextMutation`. There is no generic
`update_item`; game code keeps item-kind intent visible at call sites.

Mutations can update position, scale, rotation, origin, source, blend, clip,
color modulation, color transform, and z-order according to the item kind.
Destroying an item is idempotent through `Renderer::destroy_item`.

`ctx.render_stats` reports the previous host render's observed primitive counts,
batches, draw calls, uploads, uploaded bytes, and path class. These are
diagnostics, not controls. Do not steer gameplay or batching policy from them.
