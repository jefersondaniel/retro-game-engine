+++
title = "Change, hide and remove items"
weight = 80
+++

A coin moves to the next pickup spot, disappears at the end of the
round and comes back for a new round. Keep one sprite for all three
steps. Remove it when you leave the level.

## Send only what changes

Start with the `ItemId` returned when you [create a sprite](@/concepts/atlases-sprites.md).
Store it alongside the coin's position in your game. Put this helper
beside your game type in `src/lib.rs` with `use engine::prelude::*;`.

<!-- BEGIN COMPILED: reveal-item -->

```rust
pub fn show_at(
    ctx: &mut FrameContext<'_>,
    id: ItemId,
    position: Option<Vec2>,
) -> engine::Result<()> {
    let change = match position {
        Some(p) => SpriteMutation::new().position(p).visible(true),
        None => SpriteMutation::new().visible(false),
    };
    ctx.renderer.update_sprite(id, change)
}
```
<!-- END COMPILED: reveal-item -->

Call `show_at` from the frame callback when the player collects a
coin. Give it the frame context, the ID and `Some(next_position)` if
another coin remains. Pass `None` after the last pickup. Start another
round with the same ID and `Some(first_position)`.

The list of changes is called a **mutation**. Here the picture, origin,
scale and facing stay as they were. Showing and moving together keeps
you from showing the coin at its old position for a frame.

## What each kind of item can do

Match the update to the call that created the ID.

| Item | Method | Changes to pass |
|---|---|---|
| Sprite | `update_sprite` | `SpriteMutation` |
| Text | `update_text` | `TextMutation` |
| Mesh | `update_mesh` | `MeshMutation` |

An ID alone doesn't tell you which kind it names. Updating a sprite
with an ID that no longer names a sprite returns an error. Pass the
error back with `?` so you can find the failed update.

## Hiding an item

Try hiding the coin, moving it while hidden, then setting only
`visible(true)`. Expect it at the new position with its original
place in the drawing order. If it stays missing, check the layer.
Both visibility settings must be true. Showing the layer again leaves
individually hidden items hidden.

For a group of reusable sprites, keep their IDs in a list. These
helpers use the course's `anyhow` dependency. Call the first when
the active count changes and the second when pausing or resuming.

<!-- BEGIN COMPILED: reference-visibility -->

```rust
/// Show the first `in_use` bullets of a pool created once, and hide the
/// rest; hidden bullets keep their place and cost nothing to draw.
pub fn show_bullets(
    ctx: &mut FrameContext<'_>,
    bullets: &[ItemId],
    in_use: usize,
) -> anyhow::Result<()> {
    for (index, bullet) in bullets.iter().enumerate() {
        ctx.renderer
            .update_sprite(*bullet, SpriteMutation::new().visible(index < in_use))?;
    }
    Ok(())
}

/// Hide the whole pause menu layer while playing.
pub fn show_pause_menu(
    ctx: &mut FrameContext<'_>,
    menu: LayerId,
    paused: bool,
) -> anyhow::Result<()> {
    ctx.renderer.set_layer_visible(menu, paused)
}
```
<!-- END COMPILED: reference-visibility -->

The first helper assumes all active bullets come first. If a bullet
in the middle disappears, swap its ID with the last active ID
before reducing the count. Use that same active group for
[contact tests](@/concepts/layers-transforms.md#do-two-boxes-touch).
Hiding changes drawing. Your movement, timers and collision code
still run if you call them.

## Removing an item

Use `destroy_item` when you won't show the item again. Repeating
the removal does nothing. Destroying the whole layer also removes its
items, so discard their IDs together. See
[resource lifetime](@/concepts/resource-lifetime.md) for the images
those items used.

## Checking how drawing went

Compare `ctx.render_stats.layers_rebuilt` and `layers_reused` while
moving the coin and while standing still. The numbers describe the
last completed render attempt. A skipped frame can report zeros.
See [performance](@/advanced/batching-performance.md) before drawing
conclusions from a single frame.
