+++
title = "Unload a level safely"
weight = 160
+++

When the player goes back to the menu, you want the level's sprites
to disappear and its music to stop. You might still need the font for
the menu and the last sound effect for the score. Decide who will
release each resource before you write the screen change.

## Do You Need This?

A small game can load a fixed set of pictures and sounds once and keep
them until exit. If each new level adds another set, keep shared handles
on the game and level-only handles on the level. See [Change screens](@/tutorials/release-a-scene.md)
for a game that keeps the menu working between rounds.

## Handles Are Labels, Not Owners

Copying an `Image` gives you another way to name the same picture.
Dropping both copies leaves the picture loaded. Conversely, unloading
through either copy invalidates both. Two screens can even get the
same handle by loading the same path with the same settings.

Here is one sprite showing part of a picture packed in an atlas.
Follow each arrow to see what else disappears when you destroy
something. The renderer keeps the sprite between frames, which is
why it is called a retained item.

```text
level atlas
    │
    ▼
  image ──► sprite sheet ──► region
                               │
                               ▼
  layer ───────────────────► sprite (retained item)
```

The arrows go one way. Destroying the layer removes the sprite but
leaves the region available for another layer. Destroying the sheet
removes the region and sprite but leaves the image. Unloading the
image can remove sprites on **other layers** too. A sprite showing
the whole image depends directly on it and skips the sheet and region.

## What To Free, And How

| To free | Call | Also removes |
|---|---|---|
| One sprite, text, or mesh | `ctx.renderer.destroy_item(id)` | |
| A whole layer | `ctx.renderer.destroy_layer(layer)` | Every item on it |
| An image | `ctx.renderer.unload_image(image)` | Its sheets and regions, and sprites and meshes using it |
| An indexed image | `ctx.renderer.unload_indexed_image(image)` | Its palette variants and what shows them |
| A sprite sheet | `ctx.renderer.destroy_sprite_sheet(sheet)` | Its regions and what shows them |
| An atlas | `ctx.renderer.destroy_atlas(atlas)` | Every image in it, their palette variants and sprite sheets, and what shows them |
| An image, only if nothing shows it | `ctx.renderer.unload_image_if_unused(image)` | Its sprite sheets and regions. If any sprite or mesh uses the image, even while hidden, the call returns `false` and removes nothing |
| A font | `ctx.renderer.unload_font(font)` | Text using it |
| A sound | `ctx.audio.unload_sound(sound)` | Every playback of it (they stop) |
| A volume group | `ctx.audio.destroy_group(group)` | Stops its playbacks |
| Raw bytes or your own format | `ctx.assets.unload_binary(file)`, `ctx.assets.unload(handle)` | |

First stop updating the old level. Destroy its layers, then release its
private files. For many pictures, use `load_image_in` with a
[level atlas](@/concepts/sprite-sheets-atlases.md) and destroy that
atlas once. Keep menu pictures in a separate atlas. If you unload
one packed picture, other pictures can still occupy the same page.

If you are unsure what still uses an image, try
`unload_image_if_unused`. A hidden sprite can make it return `false`.
A copy of the image handle in your menu struct can't protect it.
The game must still decide whether the menu will need it later.

## When A Label Points At Nothing

A handle left over after cleanup is **stale**. Here is the exit test
from the [repeating level](@/concepts/loading-screens.md#the-complete-game).
Run it when leaving play, while you still have the old IDs.

<!-- BEGIN COMPILED: loading-leave -->

```rust
fn leave(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    sprite: ItemId,
    image: Image,
) -> engine::Result<()> {
    ctx.renderer.destroy_layer(layer)?;
    let error = ctx
        .renderer
        .update_sprite(sprite, SpriteMutation::new())
        .unwrap_err();
    assert!(error.is::<engine::StaleHandle>());

    assert_eq!(ctx.renderer.image_status(image)?, ResourceStatus::Ready);
    ctx.renderer.unload_image(image)?;
    let error = ctx.renderer.image_status(image).unwrap_err();
    assert!(error.is::<engine::StaleHandle>());
    Ok(())
}
```
<!-- END COMPILED: loading-leave -->

The first update must fail because the layer took its sprite with it.
The picture must still be ready at that point. After unloading, even
asking for its status must fail. Both errors must be `StaleHandle`.
Calling a cleanup method twice would be a poor test because destroying
an already removed layer is harmless.

These assertions deliberately stop the example on an unexpected result.
In a game, discard the old IDs when you replace the level. If a normal
update returns a stale handle error, look for an enemy still in the
update list or a shared picture released by the last level.

## Repeat the change

Run the repeating level for twenty rounds. Alternate `left` and `right`
in `assets/side.txt` between rounds. Check that the previous character
is gone each time. If both positions stay occupied, check that you
destroyed the right layer and only created one layer per round.

Compare memory at the same point in play after several rounds and
again near the end. Look for growth that repeats with each change.
Handle checks establish which objects are usable. They can't measure
when the host releases a texture or when the system reclaims memory.
If usage keeps climbing, check for a new atlas each round and for
binary requests left loaded after taking their bytes.
