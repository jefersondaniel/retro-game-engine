+++
title = "M.U.G.E.N-Inspired Workflows"
weight = 60
+++

## Compatibility Lives Above The Framework

The framework provides portable rendering, loading, input, audio, and lifetime
primitives. A M.U.G.E.N-oriented helper translates legacy file formats and game
semantics into those primitives. It should not make SFF, AIR, SND, or FNT a
requirement for unrelated games.

| Legacy concept | Framework/helper translation |
|---|---|
| SFF sprites/palettes | Custom `Asset` parser -> indexed images and palette variants |
| FNT/PCX bitmap font | Custom loader -> validated `BitmapFontData` -> `Font` |
| AIR animation | Pure parsed asset/helper state -> atlas/source mutations |
| Stage window | Layer/item clips in layer or screen space |
| Stage parallax | Helper-computed layer transforms or retained meshes |
| Blend syntax | Mapping to `BlendMode` and `ColorTransform` |
| SND bank/channels | Custom asset plus `Sound` handles, audio groups, and helper channel table |
| Fight HUD | High-priority retained layer with sprites/text |

## Palette Workflow

Decode one character frame into `IndexedImageData`. Create separate
`PaletteVariant` resources for P1 and P2 so later palette updates do not alias:

```rust
let indexed = renderer.create_indexed_image(IndexedImageData::new(
    frame.width,
    frame.height,
    frame.indices,
)?)?;
let p1 = renderer.palette_variant(indexed, p1_palette, MaskPolicy::Index0Transparent)?;
let p2 = renderer.palette_variant(indexed, p2_palette, MaskPolicy::Index0Transparent)?;
```

A helper can cache `(sprite group, image, palette)` mappings while the framework
continues to draw ordinary RGBA-backed sprite/mesh sources.

## Bitmap Font Workflow

The `bitmap-font-mugen` example implements only the narrow FNT v1 plus 8-bit
RLE PCX shape needed by its fixture. The loader/helper parses format data,
converts indexed pages and glyph metrics into generic builders, then calls
`create_bitmap_font`. It does not claim SFF-backed FNT v2, full PCX, or broad
M.U.G.E.N compatibility.

That boundary is deliberate: format quirks stay testable in helper code while
the renderer validates generic pages, metrics, glyph rectangles, and texture
caps.

## Stage, Ordering, And Audio Ownership

Use low-priority layers for background planes, a world layer for fighters, high
z for front effects, and a high-priority identity layer for HUD content. Camera
motion and parallax are helper-computed `Transform2D` values; stage windows map
to clips.

Create one audio group per ownership domain (character voice, announcer, UI) and
let a helper channel table decide which prior playback to stop. Timing-critical
round music should wait for sound readiness; casual hit SFX can use the queued
play-on-loading path. Resident intro-to-loop regions fit authored BGM loops when
the source is decoded and ready.

## Fixed Simulation And State

Fighting games often need a fixed simulation step. Keep an accumulator in the
game/helper:

```rust
self.accumulator += ctx.dt;
while self.accumulator >= TICK {
    self.simulate_one_tick(ctx.input);
    self.accumulator -= TICK;
}
```

The framework still delivers one `frame` callback and does not promise
determinism, replay, rollback, or save states. A helper owns input buffering,
serialization, and deterministic rules if the game needs them.

Study [Bitmap Font MUGEN](/examples/bitmap-font-mugen/),
[Custom Loader Atlas](/examples/custom-loader-atlas/), and
[Platform Scene](/examples/platform-scene/) as separate implemented pieces. A
complete M.U.G.E.N runtime remains helper/game work, not a hidden framework
feature.
