+++
title = "Atlases And Sprites"
weight = 90
+++

## Sprites Use One Source Vocabulary

A sprite is a retained quad backed by one of three resources:

```rust
SpriteSource::Image(image)
SpriteSource::AtlasRegion(region)
SpriteSource::PaletteVariant(variant)
```

All three use the same creation, mutation, ordering, clip, blend, and lifetime
APIs. Indexed behavior stays in the palette resource rather than creating a
separate item kind.

```rust
let layer = ctx.renderer.create_layer(LayerConfig::default())?;
let sprite = ctx.renderer.create_sprite(
    SpriteSource::Image(image),
    SpriteInit::new(layer)
        .position(vec2(160.0, 90.0))
        .origin(vec2(8.0, 8.0))
        .scale_uniform(2.0)
        .z(10),
)?;
```

Defaults are z 0, position/origin zero, scale one, rotation zero, no flips,
white modulation, identity color transform, alpha blending, and no clip.

## Atlases And Regions

An `Atlas` associates a spritesheet image with region resources. Rectangles use
source-image pixels and require non-zero width/height:

```rust
let sheet = ctx.assets.load_image("game/fighter.png");
let atlas = ctx.renderer.create_atlas(sheet)?;
let idle = ctx.renderer.atlas_region(
    &atlas,
    AtlasRegionRect::new(0, 0, 64, 64)?,
)?;
```

If the image is ready, region bounds are validated immediately. If it is still
loading, the region starts pending and validates when the image arrives. A
failed/out-of-bounds region draws nothing. Query
`ctx.renderer.atlas_region_status(region)?` for its `ResourceStatus`, and
`ctx.renderer.atlas_region_error(region)?` for an optional failure description.
These queries belong to the renderer that owns the region. `atlas_regions`
creates a batch from parsed spritesheet metadata with the same semantics.

The framework does not parse a named atlas format by default. Helpers and custom
loaders translate XML/JSON/legacy metadata into `AtlasRegionRect` values.

## Transform Order And Facing

Sprite-local geometry is transformed in this order:

1. subtract `origin`;
2. apply the item's `local_transform` (identity unless set);
3. apply scale and horizontal/vertical flips;
4. rotate in y-down logical coordinates;
5. add `position`;
6. apply the layer transform.

Use `flip_h(true)` and `flip_v(true)` for facing. Negative scale remains valid
transform math, but the direct flags make gameplay intent clearer.

## Extra Shapes: `local_transform`

Position, scale, flips, and rotation cover most needs. `local_transform`
adds any other `Transform2D` close to the image, before those, for shapes
they cannot make. The common one is **shear**, which slants an image like a
parallelogram: `Transform2D::shear(vec2(k, 0.0))` moves each row sideways by
`k` times its height.

A shadow on the floor, made from the character's own frame: squash it
vertically, flip it upside down, slant it away from the light, and make it
dark and half transparent.

```rust
let shadow = ctx.renderer.create_sprite(
    current_frame.clone(),
    SpriteInit::new(floor_layer)
        .origin(feet)                 // the shadow hangs from the feet
        .position(vec2(x, ground_y))
        .local_transform(Transform2D::shear(vec2(-0.6, 0.0)))
        .scale(vec2(1.0, -0.3))       // flip and squash
        .color_mod(Color::rgba(0.0, 0.0, 0.0, 0.5)),
)?;
```

`local_transform` also gives a second, independent scale stage: content that
describes "scale the image, then scale the character" keeps the first in
`local_transform` and the second in `scale`. Meshes have the same option on
`MeshInit` and `MeshMutation`.

## Animation Is Source Mutation

Store frame regions and replace only the retained sprite source:

```rust
self.frame = (self.frame + 1) % self.frames.len();
ctx.renderer.update_sprite(
    self.sprite,
    SpriteMutation::new().source(SpriteSource::AtlasRegion(self.frames[self.frame])),
)?;
```

No sprite is destroyed or recreated. Position, z, blend, and other state remain
unchanged because mutations are patches.

The framework deliberately does not own an animation timeline. A helper can
store frame duration, loop points, playback direction, offsets, flips, blend,
events, and collision metadata in pure game data. Advance that helper from your
simulation clock and apply a mutation only when the visible frame or transform
changes. This keeps authored animation semantics testable without coupling them
to a renderer backend.

For fixed-step games, advance animation in integer simulation ticks and use
presentation interpolation only for transforms that should move smoothly.
Never feed interpolated sprite state back into collision or authoritative rules.

Destroying an atlas cascades through its regions and dependent items. Destroy a
single region when only that frame should become invalid.

**Next:** [Typed Mutations and Diagnostics](/concepts/typed-mutations-diagnostics/)
lists patch behavior across every retained item. Compare
[Bouncing Sprite](/examples/bouncing-sprite/) with
[Sprite Animation](/examples/sprite-animation/).
