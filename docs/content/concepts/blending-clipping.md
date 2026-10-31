+++
title = "Blending And Clipping"
weight = 120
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
both weights from 0 to 255, where 255 means 100%:

| Weights | Effect |
|---|---|
| `(128, 127)` | Half sprite, half background: a see-through ghost, a reflection on water |
| `(64, 191)` | A faint afterimage trailing a fast character |
| `(255, 128)` | The sprite added at full strength over a background dimmed to half |
| `(0, 128)` | Only darken what is behind the sprite's shape, to half: a soft shadow |
| `(255, 255)` | The same as `Add` |

```rust
// A ghostly afterimage that copies the character's current frame.
ctx.renderer.create_sprite(
    current_frame,
    SpriteInit::new(world)
        .position(previous_position)
        .blend(BlendMode::alpha_src_dst_u8(64, 191)),
)?;
```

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

## Four Clip Spaces

Layer and item clips answer different questions:

| Clip | Follows |
|---|---|
| `ItemClip::Local` | The item's local transform and layer transform |
| `ItemClip::Screen` | Fixed logical screen coordinates |
| `LayerClip::Layer` | The layer transform |
| `LayerClip::Screen` | Fixed logical screen coordinates for every layer item |

```rust
let clip = ItemClip::screen_xywh(32.0, 32.0, 160.0, 90.0)?;
ctx.renderer.update_sprite(self.portrait, SpriteMutation::new().clip(clip))?;
```

Rectangles require finite coordinates and strictly positive size. Layer and
item clips intersect, then clamp to the logical viewport. Fractional edges round
outward when converted to a backend scissor.

Backends use rectangular scissors. A rotated local/layer clip therefore becomes
the conservative axis-aligned bounds of its transformed corners; pixels inside
that bounding rectangle can overdraw beyond the conceptual rotated shape. Use a
mesh/material solution when a true rotated mask is required.

**Next:** [Meshes](/concepts/meshes/) covers custom triangle geometry. Explore
[Blend and Clip](/examples/blend-clip/) to compare modes and clip spaces live.
