+++
title = "Layers And Camera"
weight = 70
+++

## Layers Are Stacked Sheets

Think of layers as sheets of glass stacked on top of each other: the sky at
the back, then distant hills, then the level and its characters, then the
score and health bar on top. Every sprite, text, and mesh lives on exactly
one layer, and layers decide what covers what.

```rust
let sky = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
let world = ctx.renderer.create_layer(LayerConfig { priority: 10 })?;
let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
```

A layer with a higher `priority` is drawn later, on top. The numbers only
matter relative to each other; leaving gaps (0, 10, 100) makes room to add a
layer in between later.

Give every layer a priority of its own. Two layers with the same priority,
for example two made with `LayerConfig::default()` (priority 0), still work:
their items are mixed by `z`. But the engine then cannot keep them apart,
which costs speed ([What a layer costs](#what-a-layer-costs)).

Within one layer, each item's `z` decides the order: higher `z` is drawn on
top. Items with the same `z` draw in the order you created them. So the full
rule is: layer priority first, then `z`, then creation order.

```rust
// On the world layer, the player (z 10) covers the coins (z 0).
let coin = ctx.renderer.create_sprite(SpriteSource::Image(coin_image), SpriteInit::new(world))?;
let player = ctx.renderer.create_sprite(
    SpriteSource::Image(player_image),
    SpriteInit::new(world).z(10),
)?;
```

## Coordinates

Positions are in your game's pixels (the logical resolution set in
`config`), counted from the top-left corner of the screen: x grows to the
right, y grows downwards. A positive rotation turns clockwise.

## A Camera Is A Layer Offset

The engine has no camera object; you do not need one. A layer can be moved
as a whole with a **layer transform**: move the world layer left, and the whole
level scrolls left, while the HUD layer stays where it is.

To follow the player, move the world layer by minus the camera position:

```rust
// The camera's top-left corner, in level coordinates, centered on the player.
let screen = ctx.renderer.viewport().size.as_vec2();
let camera = self.player_position - screen / 2.0;
ctx.renderer.set_layer_transform(
    self.world,
    Transform2D::translation(-camera),
)?;
```

Sprites on the world layer keep their level coordinates: a coin at
x = 3000 stays at x = 3000, and appears on screen when the camera gets
there. The HUD layer has no transform, so the score stays in the corner.

You can build a whole level this way, far wider than the screen, and leave
everything in it: items off screen are skipped automatically and cost
almost nothing. A picture that only appears off screen is copied to the
GPU when it first scrolls into view, so a large one can show up a frame
late; if it must not, prewarm it
([Loading screens](/concepts/assets-loading/#loading-screens)). The
[Scroll a bigger level](/tutorials/scroll-a-level/) tutorial builds a level
like this step by step.

To keep the camera inside the level, clamp it before using it:

```rust
let camera = camera.clamp(Vec2::ZERO, self.level_size - screen);
```

## Parallax Scrolling

Distant things seem to move slower. Give each background layer a fraction of
the camera movement:

```rust
// The hills move at half speed, the clouds at a fifth.
ctx.renderer.set_layer_transform(self.hills, Transform2D::translation(-camera * 0.5))?;
ctx.renderer.set_layer_transform(self.clouds, Transform2D::translation(-camera * 0.2))?;
ctx.renderer.set_layer_transform(self.world, Transform2D::translation(-camera))?;
```

## What A Layer Costs

The engine keeps what it built for each layer, and draws it again next
frame as it is while nothing on the layer changed. That makes layers the
main tool for keeping a scene cheap:

- **A layer where nothing changed costs almost nothing**, however many
  items it holds.
- **Changing one item rebuilds its whole layer.** Moving the character on a
  layer with a thousand tiles makes the engine go over the thousand tiles
  again.
- **Moving a layer does not rebuild it.** `set_layer_transform` hands the
  offset to the graphics chip, which moves every item on the layer at once.

So:

| Instead of | Do |
|---|---|
| Moving every item of the level to scroll it | Move the level's layer with `set_layer_transform` |
| Putting the character on the level's layer | Give the character, enemies and other things that move every frame a layer of their own |
| Putting particles or bullets on the world layer | Give them their own layer |
| Making several layers with `LayerConfig::default()` | Give each layer its own `priority` |

One exception: a layer is rebuilt when it moves if it holds text that snaps
to whole pixels (the default for text), or uses a clip in layer or item
coordinates (`LayerClip::layer`, `ItemClip::local`). Those need the final
positions. Keep the score and menus on a layer that does not move, and use
`TextSnap::Never` for text that travels with the world, such as name tags
([Text options](/concepts/text-fonts/)).

`ctx.render_stats.layers_reused` and `layers_rebuilt` show how many layers
were kept or rebuilt in the last frame
([Performance](/advanced/batching-performance/#unchanged-layers-cost-nothing)
has the full list of what rebuilds a layer).

## Screen Shake And Zoom

A layer transform can combine several moves. `Transform2D` has
`translation`, `scale`, `scale_uniform`, `rotation`, and `skew`, and
combines with `*`: in `a * b`, `b` is applied first, then `a`.

```rust
// Zoom in 2x around the screen center, with a little shake on top.
let center = screen / 2.0;
let zoom = Transform2D::translation(center)
    * Transform2D::scale_uniform(2.0)
    * Transform2D::translation(-center);
let shake = Transform2D::translation(vec2(self.shake_x, 0.0));
ctx.renderer.set_layer_transform(self.world, shake * zoom * Transform2D::translation(-camera))?;
```

Read it right to left: move the level by the camera, zoom around the
center, then shake.

## Clipping A Layer

`set_layer_clip` limits a whole layer to a rectangle, for example a minimap
window or a split-screen half; `clear_layer_clip` removes the limit.
[Blending, clipping, color effects](/concepts/blending-clipping/#clipping)
explains clips.

## Hiding A Layer

`ctx.renderer.set_layer_visible(layer, false)` hides every item on a layer,
and `true` shows them again: a pause menu, an inventory screen, or a debug
overlay that toggles with a key. The items keep their own `visible`
setting ([Hiding an item](/concepts/typed-mutations-diagnostics/#hiding-an-item)),
so an item you hid stays hidden when its layer is shown again.
Hidden layers cost nothing to draw. To get rid of a layer's items for good,
remove the layer instead.

## Removing A Layer

`ctx.renderer.destroy_layer(layer)` removes the layer and every item on it.
It is the quickest way to clear a whole screen when the player moves on, as
the [Change screens](/tutorials/release-a-scene/) tutorial does.

**Next:** [Changing items](/concepts/typed-mutations-diagnostics/) lists
everything you can change on sprites, text, and meshes. The
[Scroll a bigger level](/tutorials/scroll-a-level/) tutorial and the
[Platform Scene example](/examples/platform-scene/) show a scrolling world
layer under a fixed HUD.
