+++
title = "Draw, move and flip a sprite"
weight = 50
+++

A flag should stay planted when the wind changes. A walker should turn
without sliding sideways. Both need the same decision. Which point on the
picture should stay put when you flip it?

## What a sprite is

A sprite pairs a picture with a place on a layer. Create it once, keep
the returned `ItemId` in your game and use that ID to move it. Two sprites
can use the same image and stand in different places.

## Where a sprite's picture comes from

Start with a [loaded image](@/concepts/assets-loading.md) and a
[layer](@/concepts/layers-transforms.md). Use a 64 × 64 picture here,
such as `assets/tiles/coin_gold.png` from the course pack. For a clear
test of facing, choose a picture with different left and right sides.

Put these helpers beside your game type in `src/lib.rs`, with
`use engine::prelude::*;`. Call `place_marker` once during setup.
Pass its ID to `move_marker` in your frame callback when the position
or facing changes. The last argument is true to mirror the original.

<!-- BEGIN COMPILED: place-marker -->

```rust
pub fn place_marker(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> engine::Result<ItemId> {
    ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .origin(vec2(32., 64.))
            .position(vec2(160., 240.)),
    )
}
pub fn move_marker(
    ctx: &mut FrameContext<'_>,
    item: ItemId,
    feet: Vec2,
    left: bool,
) -> engine::Result<()> {
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().position(feet).flip_h(left))
}
```
<!-- END COMPILED: place-marker -->

## Position, size, rotation, and facing

![Two flags before and after a horizontal flip. With a corner origin the flag changes sides of the pin. With a bottom center origin the same box stays above it.](../../course/sprite-origin.svg)

The dot marks **position** on the layer. **Origin** says where to put
that pin in the unscaled picture, measured right and down from its top
left. The drawing shows the same flip with two choices of pin.

- The default origin is (0, 0). A flip takes a picture extending
  right of the pin and puts it to the left.
- With (32, 64), the bottom middle stays at (160, 240). The box runs
  from x = 128 to 192 and y = 176 to 240 in both directions.
- For a wheel, use (32, 32) so the wheel turns around its center.

Try changing only `left` while keeping `feet` at (160, 240). If the
picture still jumps, check the empty space around the drawing inside
the image. The pin measures the whole rectangle, including that space.

## Sprite sheets

For one picture from a larger image, use
`SpriteSource::SpriteRegion` in place of `SpriteSource::Image`. Measure
the origin from the chosen rectangle's corner. See
[how to group pictures](@/concepts/sprite-sheets-atlases.md).

## Animation

To walk in place, keep the pin and [change the picture on a timer](@/concepts/sprite-animation.md).
Use matching foot positions across frames.

## Extra shapes: `local_transform` {#extra-shapes-local-transform}

To work out where a corner lands, subtract the origin first. Apply
`local_transform` (for example a skew for a leaning shadow), then scale
and flip, rotate in radians, and add the position. Positive rotation
takes the right side down. The layer moves the result last. A translation
inside `local_transform` moves even the pinned point before scaling.

## Removing sprites

[Hide or remove the item](@/concepts/typed-mutations-diagnostics.md)
when the player picks it up. Keep its game position separately for
[box contact tests](@/concepts/layers-transforms.md#do-two-boxes-touch).
