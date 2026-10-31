+++
title = "Layers, Z-Order, And Transforms"
weight = 70
+++

## Retained Rendering

The renderer stores resources and items until you change or destroy them. A
typical scene has three kinds of identity:

- asset handles such as `Image` and `Font` identify source data;
- `LayerId` identifies shared ordering, transform, and clip state;
- `ItemId` identifies a retained sprite, mesh, or text item.

Create them once, store their IDs in your game, then send typed mutations from
later frames. You do not submit every draw call again each frame.

## Layers And Draw Order

Layers provide coarse scene ordering. Items add a signed `z` within their layer.
The complete stable draw key is:

```text
(layer.priority, item.z, insertion_order)
```

Higher priority and higher z draw later. Equal values preserve creation order,
so the renderer never needs an arbitrary texture sort that changes visuals.

```rust
let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
let effects = ctx.renderer.create_layer(LayerConfig { priority: 50 })?;
let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

let player = ctx.renderer.create_sprite(
    SpriteSource::Image(player_image),
    SpriteInit::new(world).z(10).position(vec2(160.0, 240.0)),
)?;
```

## Coordinate And Transform Rules

Logical coordinates start at the top-left. X increases right, Y increases down,
and positive rotation turns clockwise on screen.

`Transform2D` provides identity, translation, scale, uniform scale, rotation,
and shear.
Composition uses `parent * child`, where the child is applied first:

```rust
let camera = Transform2D::translation(vec2(-camera_x, -camera_y));
let shake = Transform2D::translation(shake_offset);
ctx.renderer.set_layer_transform(world, shake * camera)?;
```

Sprite-local transforms apply origin, scale/flip, rotation, then position before
the layer transform. Setting an origin to the sprite center makes rotation and
scale happen around that point.

## Camera-Like Movement And HUDs

The framework intentionally has no camera object. A game/helper computes the
transform that its world needs and applies it to a layer. Keep the HUD on a
separate identity-transform layer:

```rust
let viewport = ctx.renderer.viewport();
let camera = Transform2D::translation(vec2(
    viewport.size.x as f32 * 0.5 - self.player_position.x,
    viewport.size.y as f32 * 0.65 - self.player_position.y,
));
ctx.renderer.set_layer_transform(self.world_layer, camera)?;
```

This is enough for scrolling, parallax helpers, screen shake, and fixed overlays
without coupling gameplay to a framework scene system.

## Layer Clips And Lifetime

`set_layer_clip` applies one clip to every item in a layer;
`clear_layer_clip` removes it. A layer-space clip follows the layer transform,
while a screen-space clip remains fixed in logical output coordinates. An item
clip intersects the layer clip.

Destroying a layer is idempotent and cascades to all sprites, meshes, and text
items in that layer.

**Next:** [Images and Palettes](/concepts/images-palettes/) introduces drawable
source resources. [Platform Scene](/examples/platform-scene/) shows a moving
world layer and fixed HUD together.
