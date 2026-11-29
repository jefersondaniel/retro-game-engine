+++
title = "Changing Items"
weight = 80
+++

## Send Only What Changes

Once a sprite, text, or mesh is on screen, you change it by sending a
**mutation**: a list of the settings to change. Everything you leave out
stays as it was.

```rust
// Move the player and turn it to face left; its picture, size, color,
// and everything else are untouched.
ctx.renderer.update_sprite(
    self.player,
    SpriteMutation::new()
        .position(self.position)
        .flip_h(true),
)?;
```

Each kind of item has its own call and mutation type:

| Item | Create with | Change with |
|---|---|---|
| Sprite | `create_sprite(source, SpriteInit::new(layer)...)` | `update_sprite(id, SpriteMutation::new()...)` |
| Text | `create_text(TextInit::new(font, layer)...)` | `update_text(id, TextMutation::new()...)` |
| Mesh | `create_mesh(MeshInit::new(layer, source, geometry)...)` | `update_mesh(id, MeshMutation::new()...)` |

The `Init` builders and the `Mutation` builders have the same setting names,
so what you learn for creating an item also works for changing it. Passing a
text's ID to `update_sprite` is an error, which catches mix-ups early.

Sending a change is cheap: it updates the engine's copy of the item, and the
engine draws it at the end of the frame. You can send changes one by one,
as they happen in your code; there is no need to collect them first.

Sending a value the item already has does nothing at all, so a game can
resend every setting every frame without cost. A value that **does** change
makes the engine rebuild the item's layer for the next frame, and changing
a text's words, font, size or layout options also lays out its letters
again. That is why things that change every frame, such as a moving
character, are best kept on a layer of their own
([What a layer costs](@/concepts/layers-transforms.md#what-a-layer-costs)).

## What Each Kind Of Item Can Do

| Setting | Sprite | Text | Mesh |
|---|---|---|---|
| What it shows | `source`: an image, a sprite sheet region, or a palette variant | `text`, `font`, `font_size_px` | `source` and `geometry` (its triangles) |
| Position, `z` | Yes | Yes | Yes |
| Size | `scale`, `scale_uniform` | `scale`, `scale_uniform` (stretches the letters) | `scale`, `scale_uniform` |
| Rotation, `origin` | Yes | No | Yes |
| Mirror | `flip_h`, `flip_v` | A negative `scale` | A negative `scale` |
| Extra transform | `local_transform` | No | `local_transform` |
| Tint and fade | `color_mod` | `color` | `color_mod` |
| Blend mode, clip, color effects | Yes | Yes | Yes |
| Show or hide | `visible` | `visible` | `visible` |
| Layout | | `align`, `max_width` (wrapping) through `options` | |

`clear_clip()` and `clear_color_transform()` remove a clip or a color effect.
[Sprites and sprite sheets](@/concepts/atlases-sprites.md),
[Text and fonts](@/concepts/text-fonts.md), and [Meshes](@/concepts/meshes.md)
explain each setting.

## Hiding An Item

`visible(false)` hides an item without destroying it, and `visible(true)`
shows it again:

```rust
// A blinking "press start" prompt.
let blink_on = (self.time * 2.0).fract() < 0.5;
ctx.renderer.update_text(self.prompt, TextMutation::new().visible(blink_on))?;
```

A hidden item keeps its place in the draw order, so it reappears exactly
where it was, in front of and behind the same items. While hidden it costs
nothing to draw. Items can also start hidden:
`SpriteInit::new(layer).visible(false)`.

Hiding is the right tool when an item comes back: a blinking prompt, a
menu cursor, or a pool of bullets or particles where some are in use each
frame. Create the pool once, then show the items in use and hide the rest,
so each item keeps its settings and its place in the draw order. Choose this
for how it reads in your code: on a small layer, destroying and creating an
item each frame costs about the same as hiding and showing one. To hide
every item on a layer at once, such as a pause menu, use
`set_layer_visible` ([Layers](@/concepts/layers-transforms.md#hiding-a-layer)).
An item draws only while both it and its layer are visible.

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

A hidden item does not keep its picture on the graphics chip (GPU): a
picture not drawn for a while may be dropped and copied to the GPU again
when the item shows, which can take a frame. To show something large
without that delay, prewarm its picture while the item is hidden. Prewarm
takes the sprite's source, and asks again every frame:

```rust
// Every frame while the boss waits, hidden, behind the door.
ctx.renderer.prewarm(&SpriteSource::Image(self.boss_image));
```

Hidden text prepares no letters either, so a long text shows over a few
frames when it first appears; see
[Many new characters at once](@/advanced/advanced-text.md#many-new-characters-at-once).

Fading an item out with `color_mod` alpha `0.0` is different: the item
still draws, invisibly, and still costs a draw.

## Removing An Item

`ctx.renderer.destroy_item(id)` removes a sprite, text, or mesh. Removing an
item that is already gone does nothing, so it is safe to call twice. After
that, changing the ID returns an error.

To clear many items at once, such as everything on a screen, destroy their
layer: `ctx.renderer.destroy_layer(layer)` removes every item on it.

## Checking How Drawing Went

`ctx.render_stats` holds numbers about the last frame that was drawn, useful
for performance checks: how many draw calls it took, how many images were
sent to the graphics chip, how much graphics memory textures use.
[Performance](@/advanced/batching-performance.md) explains what the numbers
mean and what to do about them.

**Next:** [Text and fonts](@/concepts/text-fonts.md) puts scores, menus, and
dialogue on screen. The [Blend and Clip example](@/examples/blend-clip.md)
changes items' blend modes and clips live.
