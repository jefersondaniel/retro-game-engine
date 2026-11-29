+++
title = "Blending, Clipping, And Color Effects"
weight = 140
+++

## Blend Modes

When the renderer draws a sprite, its pixels land on top of what is already
on screen. The **blend mode** decides how the two combine. Below, `S` is the
sprite's color, `a` its alpha (0 transparent, 1 opaque), and `D` the color
already on screen.

| Mode | Result | Typical use |
|---|---|---|
| `Alpha` **(default)** | `S·a + D·(1 - a)` | Ordinary sprites and text: opaque pixels cover, transparent ones show through |
| `Add` | `D + S·a` | Light: glows, fire, sparks, lasers. Black adds nothing, so a black background disappears |
| `Subtract` | `D - S·a` | Darkening: shadows cast as light removal, "negative light" effects |
| `Multiply` | `D·S` where opaque | Tinting what is behind: colored glass, a dark vignette, shadows that keep the floor's texture |
| `AlphaSrcDst { src, dst }` | `S·src + D·dst` where opaque | Weighted mixes; see below |
| `None` | `S·a` | Replace what is there without blending |

Set the mode when creating the item, or change it later with a mutation:

```rust
let glow = ctx.renderer.create_sprite(
    SpriteSource::Image(glow_image),
    SpriteInit::new(effects_layer)
        .position(vec2(180.0, 90.0))
        .blend(BlendMode::Add),
)?;
ctx.renderer.update_sprite(glow, SpriteMutation::new().blend(BlendMode::Alpha))?;
```

**Transparent pixels never change the screen, in any mode.** Every mode fades
toward `D` as alpha falls. A sprite's transparent background therefore stays
invisible with `Add`, `Multiply`, or a weighted blend, too: only its visible
pixels affect the screen, never its bounding rectangle.

**Weighted blends** give exact control over how much of the sprite and how
much of the screen survive. `BlendMode::alpha_src_dst_u8(src, dst)` takes
both weights from 0 to 255, where 255 means 100%; `BlendMode::alpha_src_dst(src, dst)`
takes them from `0.0` to `1.0`, for weights in other units, such as content that
counts them out of 256 ([BlendWeight](@/reference/blend-weight.md)):

| Weights | Effect |
|---|---|
| `(128, 127)` | Half sprite, half background: a see-through ghost, a reflection on water |
| `(64, 191)` | A faint afterimage trailing a fast character |
| `(255, 128)` | The sprite added at full strength over a background dimmed to half |
| `(0, 128)` | Only darken what is behind the sprite's shape, to half: a soft shadow |
| `(255, 255)` | The same as `Add` |

```rust
// A ghostly afterimage that copies the character's current frame.
let ghost = ctx.renderer.create_sprite(
    current_frame,
    SpriteInit::new(world)
        .position(previous_position)
        .blend(BlendMode::alpha_src_dst_u8(64, 191)),
)?;
self.afterimages.push((ghost, 0.2)); // remove it after 0.2 seconds
```

Keep afterimages in a list with a timer, and remove each one with
`ctx.renderer.destroy_item(ghost)` when its time is up, or they pile up on
screen.

Blend modes cover the common 2D compositing effects without custom shaders.
A game converting another tool's blend settings maps them onto these modes.

## Color Effects: `color_mod` And `ColorTransform`

Two settings change a sprite's colors without touching its image, so they
cost no texture upload and can change every frame.

**`color_mod`** multiplies every pixel by a color: `Color::rgb(1.0, 0.5, 0.5)`
tints red, and an alpha below 1 fades the sprite out.

**`ColorTransform`** applies a few classic effects, in this order:

1. **Desaturate:** move each pixel toward its gray. `desaturate(1.0)` is
   fully black and white, `0.5` halfway.
2. **Invert:** turn each color into its negative (`with_invert()`).
3. **Multiply** by `color_mod`.
4. **Add** a color. Values may be negative: a positive add brightens toward a
   flash, a negative one darkens.
5. **Clamp** the result to the displayable range.

Each step is easiest to understand from an effect:

```rust
// A white flash when a character is hit.
let hit = ColorTransform::flash(Color::rgb(1.0, 1.0, 1.0));

// Everything frozen in time: fully gray.
let frozen = ColorTransform::grayscale(1.0);

// A "negative" super-move screen.
let negative = ColorTransform::inverted();

// Darken toward night without any new texture.
let night = ColorTransform::identity().add(Color::rgb(-0.3, -0.3, -0.1));

ctx.renderer.update_sprite(self.player, SpriteMutation::new().color_transform(hit))?;
// Later, back to normal; color_mod is untouched.
ctx.renderer.update_sprite(self.player, SpriteMutation::new().clear_color_transform())?;
```

Effects combine with the builder methods: `.desaturate(amount)`,
`.with_invert()`, `.without_invert()`, `.add(color)`.

**Gray is a choice.** Desaturation weighs red, green, and blue by how bright
each looks to the eye. The default, `GrayscaleWeights::REC_601`
(0.299, 0.587, 0.114), is the classic TV formula. Pick others with
`GrayscaleWeights::new(r, g, b)` when matching another tool; they must add up
to 1:

```rust
let gray = ColorTransform::grayscale(1.0)
    .with_grayscale_weights(GrayscaleWeights::new(0.3, 0.59, 0.11)?);
```

**Recoloring a whole layer.** To tint or fade everything on a layer, use
[`set_layer_color`](@/concepts/layers-transforms.md#fading-a-layer) instead of
changing every item. It applies after each item's own color and never rebuilds
the layer.

**Converting palette effects.** Tools often describe an effect as
"add `a`, then multiply by `m`": `(color + a) · m`. That equals
`color · m + a · m`, so set `color_mod` to `m` and add `a · m`:

```rust
// (color + (0.2, 0.0, 0.0)) * (0.5, 0.5, 1.0)
let m = Color::rgb(0.5, 0.5, 1.0);
ctx.renderer.update_sprite(
    sprite,
    SpriteMutation::new()
        .color_mod(m)
        .color_transform(ColorTransform::identity().add(Color::rgb(0.2 * 0.5, 0.0, 0.0))),
)?;
```

## Clipping

A **clip** is a rectangle that limits where something is drawn: anything
outside it is cut off. Games use clips for:

- a health bar that fills: clip the full bar's picture to the current
  health;
- a minimap or a split-screen half: clip a whole layer to its window;
- a scrolling dialogue box: clip the text to the box so lines that scroll out
  disappear at its edge;
- a character portrait inside a frame.

A clip goes on one item (`ItemClip`) or on a whole layer (`LayerClip`), and
its rectangle is measured in one of two ways:

| Clip | The rectangle is measured | Use it when |
|---|---|---|
| `ItemClip::local_xywh(x, y, w, h)` | In the item's own pixels, so it moves and scales with the item | Cutting part of a picture: a filling health bar |
| `ItemClip::screen_xywh(x, y, w, h)` | In screen pixels, fixed | Keeping an item inside a fixed window on screen |
| `LayerClip::layer_xywh(x, y, w, h)` | In the layer's coordinates, so it scrolls with the layer's camera | A window that belongs to the level |
| `LayerClip::screen_xywh(x, y, w, h)` | In screen pixels, fixed | A minimap or split-screen half |

A health bar that shows the current health, from a 100 x 8 picture of a full
bar:

```rust
let fill = self.health as f32 / self.max_health as f32; // 0.0 to 1.0
let clip = ItemClip::local_xywh(0.0, 0.0, 100.0 * fill.max(0.01), 8.0)?;
ctx.renderer.update_sprite(self.health_bar, SpriteMutation::new().clip(clip))?;
```

A dialogue box whose text layer only shows inside the box:

```rust
ctx.renderer.set_layer_clip(self.dialogue, LayerClip::screen_xywh(16.0, 120.0, 288.0, 48.0)?)?;
```

A clip rectangle needs a width and height above zero (hence the `max(0.01)`
above). When an item and its layer both have clips, only the part inside
both is drawn. `SpriteMutation::new().clear_clip()` and
`ctx.renderer.clear_layer_clip(layer)` remove a clip.

Clips are always upright rectangles. If a layer or item is rotated, its clip
becomes the upright box around the rotated rectangle, so a little more can
show at the corners.

**Next:** [Meshes](@/concepts/meshes.md) draws shapes other than rectangles.
The [Blend and Clip example](@/examples/blend-clip.md) shows every blend mode and
clip kind live.
