+++
title = "Blending And Clipping"
weight = 120
+++

## Blend State Is Per Item

Sprites, meshes, and text default to straight-alpha blending. Set another mode
on the initializer or mutation when the visual needs it:

```rust
let glow = ctx.renderer.create_sprite(
    SpriteSource::Image(glow_image),
    SpriteInit::new(effects_layer)
        .position(vec2(180.0, 90.0))
        .blend(BlendMode::Add),
)?;
```

| Mode | Typical use |
|---|---|
| `None` | Replace destination color without blending |
| `Alpha` | Ordinary transparent sprites and text |
| `Add` | Add source contribution for light/glow effects |
| `Subtract` | Subtractive/darkening legacy effects |
| `Multiply` | Shadows, tint masks, and dark overlays |
| `Add1` | Full additive legacy-style source/destination combination |
| `AddAlpha` | Additive result weighted by source alpha |
| `AlphaSrcDst { src, dst }` | Custom alpha-combine weights in 0..=255 |
| `AddSrcDst { src, dst }` | Custom additive weights in 0..=255 |

Use `BlendMode::alpha_src_dst_u8` and `add_src_dst_u8` to name custom-weight
construction. Helpers can translate format-specific blend syntax into these
generic modes; game content should not require custom shaders for common 2D
compositing.

## Modulation And Color Transforms

`color_mod` multiplies sampled RGBA and is useful for tint/opacity.
`ColorTransform` adds common post-sample effects:

```rust
let hit_flash = ColorTransform::flash(Color::rgb(0.6, 0.2, 0.1));
ctx.renderer.update_sprite(
    self.player,
    SpriteMutation::new().color_transform(hit_flash),
)?;
```

The defined order is: sample texture RGB, desaturate, multiply by `color_mod`,
add transform RGB, optionally invert RGB, then clamp straight-alpha output.
Helpers include `flash`, `grayscale`, and `inverted`. Call
`clear_color_transform()` to return to identity without changing modulation.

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
