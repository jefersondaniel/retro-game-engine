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
engine draws it at the end of the frame. There is no need to batch changes
yourself, but sending the same unchanged value every frame is wasted work
for text in particular, which lays out its letters again when its text,
font, size, or layout options change.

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
| Layout | | `align`, `max_width` (wrapping) through `options` | |

`clear_clip()` and `clear_color_transform()` remove a clip or a color effect.
[Sprites and sprite sheets](/concepts/atlases-sprites/),
[Text and fonts](/concepts/text-fonts/), and [Meshes](/concepts/meshes/)
explain each setting.

## Hiding An Item

There is no "hidden" flag. To hide an item for a moment, fade it out:
`SpriteMutation::new().color_mod(Color::rgba(1.0, 1.0, 1.0, 0.0))`, and
bring it back with an alpha of `1.0`. To hide many items together, put them
on one layer and clip the layer away, or destroy the layer and create it
again when needed.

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
[Performance](/advanced/batching-performance/) explains what the numbers
mean and what to do about them.

**Next:** [Text and fonts](/concepts/text-fonts/) puts scores, menus, and
dialogue on screen. The [Blend and Clip example](/examples/blend-clip/)
changes items' blend modes and clips live.
