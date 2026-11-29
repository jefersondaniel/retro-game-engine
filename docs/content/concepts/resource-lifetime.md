+++
title = "Freeing Resources"
weight = 160
+++

## Do You Need This?

Everything your game loads or puts on screen stays until you remove it. A
small game can simply keep everything for its whole run: a few levels' worth
of pictures and sounds fits easily in memory.

Freeing things matters when:

- **the game has many levels or areas**, and keeping all of their files would
  use more and more memory;
- **it runs on phones or handhelds**, which have far less memory than a PC;
- **players play for hours**, loading new content as they go.

The usual moment is a screen change: when the player leaves a level, free
what only that level used. The [Change screens](@/tutorials/release-a-scene.md)
tutorial does exactly that.

## What To Free, And How

There are two kinds of things to free: what is **on screen**, and what was
**loaded**.

| To free | Call | Also removes |
|---|---|---|
| One sprite, text, or mesh | `ctx.renderer.destroy_item(id)` | |
| A whole layer | `ctx.renderer.destroy_layer(layer)` | Every item on it |
| An image | `ctx.renderer.unload_image(image)` | Sprites, meshes, and sprite regions that show it |
| An indexed image | `ctx.renderer.unload_indexed_image(image)` | Its palette variants and what shows them |
| A sprite sheet | `ctx.renderer.destroy_sprite_sheet(sheet)` | Its regions and what shows them |
| An atlas | `ctx.renderer.destroy_atlas(atlas)` | Every image in it, their palette variants and sprite sheets, and what shows them |
| An image, only if nothing shows it | `ctx.renderer.unload_image_if_unused(image)` | Nothing: it returns `false` and keeps the image while a sprite or mesh, hidden or not, shows it |
| A font | `ctx.renderer.unload_font(font)` | Text using it |
| A sound | `ctx.audio.unload_sound(sound)` | Every playback of it (they stop) |
| A volume group | `ctx.audio.destroy_group(group)` | Stops its playbacks |
| Raw bytes or your own format | `ctx.assets.unload_binary(file)`, `ctx.assets.unload(handle)` | |

A level that loaded a sprite sheet, a music track, and an effect, and put a
world layer and a HUD layer on screen, frees itself like this:

```rust
fn leave_level(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    // What is on screen: destroying the layers removes their items.
    ctx.renderer.destroy_layer(self.world)?;
    ctx.renderer.destroy_layer(self.hud)?;
    // What was loaded.
    ctx.renderer.destroy_sprite_sheet(self.sheet)?;
    ctx.renderer.unload_image(self.sheet_image)?;
    ctx.audio.unload_sound(self.music)?; // also stops the music
    ctx.audio.unload_sound(self.hit_sound)?;
    Ok(())
}
```

A level that loads many separate pictures has a shorter way: load them into
one atlas with `load_image_in(level_atlas, path)`, and free them all with
one `ctx.renderer.destroy_atlas(level_atlas)`
([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)).

Freed pictures leave the graphics chip's memory in the next frame, not
right away; the handles stop working at once.

Keep things every screen uses, such as the UI font or the menu sound, in
your game struct and never free them; load them once in `new`.

## Handles Are Labels, Not Owners

A handle such as `Image`, `Sound`, or `ItemId` is a small label, and you can
copy it freely. Copying does not copy the file, and dropping a copy does not
free anything: only the calls above free things. So:

- forgetting to free something keeps it in memory (a leak, but harmless in a
  small game);
- freeing something while a copy of its label is still in use makes that
  copy point at nothing.

Freeing something twice does nothing the second time, so cleanup code does
not need to track what is already gone.

## When A Label Points At Nothing

Using a label whose thing was freed returns an error from the engine call:
for example, updating a sprite that was removed when its layer was destroyed.
That usually means the game kept an ID it should have dropped, and `?` will
end the game with an error that says what kind of handle it was.

If your game expects this sometimes, for example an enemy whose sprite may
already be gone, check for that one error and carry on:

```rust
let result = ctx.renderer.update_sprite(enemy.sprite, SpriteMutation::new().position(enemy.position));
if let Err(error) = result {
    if error.downcast_ref::<engine::StaleHandle>().is_none() {
        return Err(error); // a different problem: report it
    }
    enemy.alive = false; // its sprite is gone; stop updating it
}
```

The cleaner fix is to remove the enemy from your own list at the moment you
destroy its sprite.

**Next:** [Background work](@/concepts/background-work.md) runs heavy
calculations without slowing the game.
