+++
title = "Scroll, zoom and select a world item"
weight = 70
+++

Keep the score still while the level scrolls. Then use the same camera
to find what the pointer is over. Start with a layer for the world and
one for the score, as in [Scroll a level](@/tutorials/scroll-a-level.md).

## Layers are stacked sheets

Give each layer a distinct `LayerConfig` priority. Lower numbers draw
first. With equal priorities, item `z` decides, then creation order.
A high `z` cannot lift an item above a layer with higher priority.

![A window moves right over a level. A coin shifts left within the window while the score stays at the top left.](../../course/layer-view.svg)

The outlines show two views of one world. Move the scenery and actors
together. Leave the score layer at its starting transform so its position
always means the same place on the screen.

## Coordinates

World positions measure right and down from the level's top left.
Screen positions measure from the game picture's top left. Use the
logical viewport size even when the window is larger. At 2× zoom a
640 × 360 picture shows 320 × 180 world units.

## A camera is a layer offset

Put this type beside your game in `src/lib.rs` with
`use engine::prelude::*;`. Supply positive level dimensions and a
positive finite zoom. The target is the world point to follow.

<!-- BEGIN COMPILED: follow-view -->

```rust
pub struct View {
    pub corner: Vec2,
    pub zoom: f32,
}
impl View {
    pub fn follow(target: Vec2, level: Vec2, screen: Vec2, zoom: f32) -> Self {
        assert!(zoom.is_finite() && zoom > 0.);
        let visible = screen / zoom;
        let travel = level - visible;
        let wanted = target - visible * 0.5;
        let corner =
            wanted.clamp(Vec2::ZERO, travel.max(Vec2::ZERO)) + travel.min(Vec2::ZERO) * 0.5;
        Self { corner, zoom }
    }
    pub fn transform(&self) -> Transform2D {
        Transform2D::scale_uniform(self.zoom) * Transform2D::translation(-self.corner)
    }
    pub fn world(&self, screen_point: Vec2) -> Vec2 {
        self.corner + screen_point / self.zoom
    }
    pub fn hits(&self, point: Option<Vec2>, top_left: Vec2, size: Vec2) -> bool {
        point.is_some_and(|p| {
            let world = self.world(p);
            world.cmpge(top_left).all() && world.cmplt(top_left + size).all()
        })
    }
}
```
<!-- END COMPILED: follow-view -->

Subtract half the visible size to put the target in the middle.
Limit that corner separately on each axis. For a long level, stop
at zero or at the last corner that still fills the screen. For a
short level the available travel is negative. Clamp to zero first
and add half that negative distance to center the level.

Try these values with a 640 × 360 screen and target (500, 200).

| Level | Zoom | World point at screen top left |
|---|---|---|
| 400 × 200 | 1× | (−120, −80) |
| 1200 × 200 | 1× | (180, −80) |
| 1200 × 600 | 2× | (340, 110) |

## Select a box

Call this from your frame callback after moving the target. Pass
the box's top left and size in world units. For a bottom center
origin subtract half the width and the full height from the sprite
position first, assuming no scaling or rotation.

<!-- BEGIN COMPILED: select-box -->

```rust
pub fn point_at_box(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    target: Vec2,
    level: Vec2,
    zoom: f32,
    top_left: Vec2,
    size: Vec2,
) -> engine::Result<bool> {
    let screen = ctx.renderer.viewport().size.as_vec2();
    let view = View::follow(target, level, screen, zoom);
    ctx.renderer.set_layer_transform(layer, view.transform())?;
    Ok(view.hits(ctx.input.pointer().position(), top_left, size))
}
```
<!-- END COMPILED: select-box -->

The result means the pointer is over the box. For a click, also
require a [new press](@/concepts/pointer-touch.md). A missing point
misses. Left and top edges count, right and bottom edges belong to
the next box. Skip hidden targets yourself. This tests a rectangle,
including any transparent pixels inside it.

In the last row above, subtract (340, 110) from (480, 210) and
double the result to get screen point (280, 200). Selection runs
those steps backwards. If hits drift as you scroll, check that
all world layers received the same transform that frame.

## Do two boxes touch?

For two moving objects, stay in world units. Give each box a top
left and positive size, with sides parallel to the axes.

<!-- BEGIN COMPILED: boxes-touch -->

```rust
pub fn touching(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    let a_end = a + a_size;
    let b_end = b + b_size;
    a.x <= b_end.x && b.x <= a_end.x && a.y <= b_end.y && b.y <= a_end.y
}
```
<!-- END COMPILED: boxes-touch -->

Both horizontal spans must meet and both vertical spans must meet.
Two 10 × 10 boxes starting at (0, 0) and (10, 10) touch at a corner.
Move the second one right by one and they miss. For overlap with
positive area only, change all four comparisons to strict less-than.

## Parallax scrolling

For distant hills, translate a separate background layer by half
the camera offset. Use its own offset when testing a hill.

## Screen shake and zoom

Read transform products from right to left. To shake by a few screen
units, multiply the view transform on the left by a translation.
Subtract that shake from the pointer before calling `world`.

## What a layer costs

Changing one actor can rebuild its whole layer. Separate moving
actors from fixed tiles so the tiles can be reused while scrolling.
[Measure the result](@/advanced/batching-performance.md).

## Clipping a layer

Use `set_layer_clip` to limit drawing to a
[rectangle](@/concepts/blending-clipping.md#clipping). Test that
limit separately when selecting.

## Hiding a layer

`set_layer_visible` preserves [each item's visibility](@/concepts/typed-mutations-diagnostics.md#hiding-an-item).

## Fading a layer

Use `set_layer_color` with [LayerColor](@/reference/layer-color.md)
to dim the world while leaving a menu bright. Apply it to both
scenery and actors if they have separate layers.

## Removing a layer

`destroy_layer` removes every item on it. Keep persistent controls
on a separate layer.
