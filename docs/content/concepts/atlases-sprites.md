+++
title = "Sprites And Sprite Sheets"
weight = 50
+++

## What A Sprite Is

A **sprite** is a picture on screen: a character, a coin, a tree, a
bullet. You create it once with a picture, a layer, and a position, and it
stays on screen, drawn every frame, until you destroy it. To move, flip, or
animate it, you send it changes.

```rust
// In new: load the picture, make a layer, put the sprite on screen.
let image = ctx.assets.load_image("game/sprites/tree.png");
let world = ctx.renderer.create_layer(LayerConfig::default())?;
let tree = ctx.renderer.create_sprite(
    SpriteSource::Image(image),
    SpriteInit::new(world).position(vec2(160.0, 90.0)),
)?;

// Later, in frame: move it.
ctx.renderer.update_sprite(tree, SpriteMutation::new().position(vec2(170.0, 90.0)))?;
```

`create_sprite` returns an `ItemId`; keep it in your game struct to change
the sprite later. Sprites use nearest sampling by default. For a smoother
scaled image on the GPU, choose `TextureFilter::Linear` with
`ImageData::with_filter`. A fractional scale can still make pixel widths
uneven.

## Where A Sprite's Picture Comes From

A sprite shows one of three kinds of picture, its **source**:

| Source | Use it for | Example |
|---|---|---|
| `SpriteSource::Image(image)` | One picture in its own file | A background, a single prop |
| `SpriteSource::SpriteRegion(region)` | One picture out of a sprite sheet | Each frame of a walk animation |
| `SpriteSource::PaletteVariant(variant)` | An indexed picture with a chosen palette | The same fighter in player 1 and player 2 colors ([Images and palettes](@/concepts/images-palettes.md)) |

All three work the same way afterwards: the same position, scale, flips,
layers, and effects.

**How pictures reach the screen.** A picture is drawn by the graphics chip
(GPU), from its own copy of the picture, called a **texture**. Sprites that
are drawn one after another and use the same texture are drawn together in
one request to the GPU, a **draw call**; switching textures starts a new
one. A few dozen sprites never notice. With hundreds of small pictures,
it pays to have them share a texture: the next page,
[Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md), shows how.

## Position, Size, Rotation, And Facing

`SpriteInit` (when creating) and `SpriteMutation` (when changing) take the
same settings:

| Setting | Default | What it does |
|---|---|---|
| `position(vec2(x, y))` | `(0, 0)` | Where the sprite's origin goes, in game pixels from the top-left of the screen |
| `origin(vec2(x, y))` | `(0, 0)`, the picture's top-left corner | The point of the picture placed at `position`, and the point it flips and rotates around |
| `scale(vec2(x, y))`, `scale_uniform(s)` | `1` | Size multiplier: `2.0` doubles it |
| `rotation(radians)` | `0` | Turns it clockwise around the origin |
| `flip_h(true)`, `flip_v(true)` | off | Mirrors it left-right or upside down, around the origin |
| `z(n)` | `0` | Which sprites in the same layer draw on top: higher is in front |
| `visible(bool)` | `true` | Hides the sprite without destroying it; it keeps its place and costs nothing while hidden ([Hiding an item](@/concepts/typed-mutations-diagnostics.md#hiding-an-item)) |

**Set the origin first** when a sprite flips or rotates. A character that
should turn around in place needs its origin at its middle; a rotating
propeller needs it at its center:

```rust
let propeller = ctx.renderer.create_sprite(
    SpriteSource::Image(propeller_image),
    SpriteInit::new(world)
        .origin(vec2(16.0, 16.0))      // the center of a 32 x 32 picture
        .position(vec2(200.0, 60.0)),  // so the center sits here
)?;
// Every frame, spin it: two full turns per second.
self.angle += std::f32::consts::TAU * 2.0 * ctx.dt.as_secs_f32();
ctx.renderer.update_sprite(propeller, SpriteMutation::new().rotation(self.angle))?;
```

To make a character face left, flip it: `flip_h(true)`. Drawing the art
facing one way and flipping it saves half the pictures.

## Sprite Sheets

Game art usually comes as **sprite sheets**: one image holding many pictures,
such as every pose of a character. Using one image for many sprites keeps
the files tidy, and lets the engine draw them faster, since sprites that
share an image can be drawn together
([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md) explains why,
and what to do when your pictures come as separate files).

To show one picture of a sheet, make a **sprite sheet** over the image, then
a **sprite region** for each rectangle you need:

```rust
let image = ctx.assets.load_image("game/sprites/hero-sheet.png");
let sheet = ctx.renderer.create_sprite_sheet(image)?;
let idle = ctx.renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 64, 64)?)?;
let walk_1 = ctx.renderer.sprite_region(&sheet, SpriteRegionRect::new(64, 0, 64, 64)?)?;
let walk_2 = ctx.renderer.sprite_region(&sheet, SpriteRegionRect::new(128, 0, 64, 64)?)?;

let hero = ctx.renderer.create_sprite(
    SpriteSource::SpriteRegion(idle),
    SpriteInit::new(world).position(vec2(100.0, 120.0)),
)?;
```

`SpriteRegionRect::new(x, y, width, height)` is in the sheet's own pixels.
You can create regions while the sheet is still loading. A rectangle that
falls outside the image shows nothing; `ctx.renderer.sprite_region_error(region)?`
says why.

**Where the rectangles come from.** Art packs and tools ship a file listing
every picture's rectangle: an XML file in many free packs, JSON from
TexturePacker or Aseprite. For a few pictures you can copy the numbers by
hand, as the [Animate it](@/tutorials/animate-a-spritesheet.md) tutorial does.
For many, read that file with your own loader and create all regions at once
with `ctx.renderer.sprite_regions(&sheet, rects)`; the
[Custom Loader Sprite Sheet example](@/examples/custom-loader-sprite-sheet.md) reads the XML
file that comes with the bundled Kenney art.

## Animation

An animation is switching the sprite's picture over time. The engine leaves
the timing to you, so your game decides the speed, the order, and when to
loop or stop:

```rust
// In the game struct: `walk: Vec<SpriteRegion>`, `frame: usize`, `timer: f32`.
const FRAME_TIME: f32 = 0.1; // ten pictures per second

self.timer += ctx.dt.as_secs_f32();
if self.timer >= FRAME_TIME {
    self.timer -= FRAME_TIME;
    self.frame = (self.frame + 1) % self.walk.len();
    ctx.renderer.update_sprite(
        self.hero,
        SpriteMutation::new().source(SpriteSource::SpriteRegion(self.walk[self.frame])),
    )?;
}
```

Only the picture changes; position, flips, and everything else stay as they
were. A game with many animations usually stores each one as data (its
frames, how long each lasts, whether it loops) and plays it with a small
function like this one.

## Extra Shapes: `local_transform`

Position, scale, flips, and rotation cover most needs. `local_transform`
adds any other `Transform2D` close to the image, before those, for shapes
they cannot make. The common one is **skew**, which slants an image like a
parallelogram: `Transform2D::skew(vec2(k, 0.0))` moves each row sideways by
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
        .local_transform(Transform2D::skew(vec2(-0.6, 0.0)))
        .scale(vec2(1.0, -0.3))       // flip and squash
        .color_mod(Color::rgba(0.0, 0.0, 0.0, 0.5)),
)?;
```

`local_transform` also gives a second, independent scale stage: content that
describes "scale the image, then scale the character" keeps the first in
`local_transform` and the second in `scale`. Meshes have the same option on
`MeshInit` and `MeshMutation`.

The full order the engine applies is: move the origin to (0, 0), apply
`local_transform`, scale and flip, rotate, move to `position`, then apply the
layer's transform ([Layers and camera](@/concepts/layers-transforms.md)).

## Removing Sprites

`ctx.renderer.destroy_item(id)` removes one sprite (or any other item). Destroying its layer
removes every sprite on it, and destroying a sprite sheet removes the sprites
that show its regions. [Freeing resources](@/concepts/resource-lifetime.md) explains
when to free the images themselves.

**Next:** [Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)
explains when many pictures should share a texture, and how. To see sprites working, compare
[Bouncing Sprite](@/examples/bouncing-sprite.md) with
[Sprite Animation](@/examples/sprite-animation.md).
