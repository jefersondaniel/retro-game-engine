+++
title = "Meshes"
weight = 150
+++

## When A Sprite Is Not Enough

A sprite is always a rectangle (or a rectangle scaled, rotated, or slanted).
A **mesh** is a picture on any shape you build from triangles. Games use
meshes for:

- a floor that narrows into the distance, for a pseudo-3D look;
- a wavy strip of water, or a flag rippling in the wind;
- a light cone that fades from bright to transparent;
- a circular cooldown indicator, or a polygon-shaped health gauge.

A mesh behaves like any other item: it lives on a layer, has an `ItemId`,
a position, rotation, scale, `z`, blend mode, clip, and color effects. Only
its shape is yours to describe.

## Describing A Shape

A mesh is a list of **vertices** (corner points) and a list of
**triangles**, each made of three vertices. Every vertex has:

- `position`: where the corner is, in pixels, relative to the mesh's
  position;
- `uv`: which point of the picture is shown at that corner, from `(0, 0)`
  for the picture's top-left to `(1, 1)` for its bottom-right;
- `color`: a tint for that corner; colors blend smoothly across the triangle.

Triangles are given as **indices**: positions in the vertex list. Two
triangles make a four-sided shape.

A floor that narrows toward the horizon, from a ground picture:

```rust
let ground = ctx.assets.load_image("game/sprites/ground.png");

let corner = |x: f32, y: f32, u: f32, v: f32| MeshVertex {
    position: vec2(x, y),
    uv: vec2(u, v),
    color: Color::WHITE,
};
let floor = MeshGeometry::indexed_triangles(
    vec![
        corner(120.0, 0.0, 0.0, 0.0),   // 0: far left
        corner(200.0, 0.0, 1.0, 0.0),   // 1: far right
        corner(0.0, 80.0, 0.0, 1.0),    // 2: near left
        corner(320.0, 80.0, 1.0, 1.0),  // 3: near right
    ],
    vec![0, 1, 2, 2, 1, 3], // two triangles: 0-1-2 and 2-1-3
)?;

let floor_mesh = ctx.renderer.create_mesh(
    MeshInit::new(world, MeshSource::Image(ground), floor).position(vec2(0.0, 100.0)),
)?;
```

## Gradients And Light

Vertex colors tint each corner, and the tint blends across the triangle. A
light cone from a lamp, bright at the lamp and transparent at the floor,
drawn with additive blending so it brightens what is behind it:

```rust
let warm = |alpha: f32| Color::rgba(1.0, 0.85, 0.5, alpha);
let cone = MeshGeometry::indexed_triangles(
    vec![
        MeshVertex { position: vec2(0.0, 0.0), uv: vec2(0.5, 0.0), color: warm(0.6) },   // lamp
        MeshVertex { position: vec2(-60.0, 120.0), uv: vec2(0.0, 1.0), color: warm(0.0) }, // floor left
        MeshVertex { position: vec2(60.0, 120.0), uv: vec2(1.0, 1.0), color: warm(0.0) },  // floor right
    ],
    vec![0, 1, 2],
)?;
let light = ctx.renderer.create_mesh(
    MeshInit::new(effects, MeshSource::Image(white_pixel), cone)
        .position(lamp_position)
        .blend(BlendMode::Add),
)?;
```

`white_pixel` is a 1 x 1 white image (`ImageData::rgba8(1, 1, vec![255; 4])`),
so the vertex colors alone decide the look.

## Moving Shapes

Changing a mesh's position, rotation, or scale is as cheap as for a sprite.
To change its shape, send new geometry: a wavy water strip rebuilds its
vertices each frame from a sine wave.

```rust
// `self.time` counts seconds; the strip is 320 x 16 pixels in 33 columns.
let mut vertices = Vec::with_capacity(66);
let mut indices = Vec::with_capacity(32 * 6);
for column in 0..=32u32 {
    let x = column as f32 * 10.0;
    let wave = (x * 0.05 + self.time * 3.0).sin() * 2.0;
    let u = column as f32 / 32.0;
    vertices.push(MeshVertex { position: vec2(x, wave), uv: vec2(u, 0.0), color: Color::WHITE });
    vertices.push(MeshVertex { position: vec2(x, 16.0), uv: vec2(u, 1.0), color: Color::WHITE });
    if column < 32 {
        let top_left = column * 2;
        indices.extend([top_left, top_left + 2, top_left + 1, top_left + 1, top_left + 2, top_left + 3]);
    }
}
let geometry = MeshGeometry::indexed_triangles(vertices, indices)?;
ctx.renderer.update_mesh(self.water, MeshMutation::new().geometry(geometry))?;
```

Rebuilding a small mesh like this every frame is fine. Rebuilding meshes
with thousands of vertices every frame costs real time; change their
position or transform instead when you can.

## Pictures On A Mesh

`MeshSource` takes the same three kinds of picture as a sprite: an image,
a spritesheet region, or a palette variant. With an image or palette
variant, `uv` values outside 0 to 1 repeat the picture when the mesh uses
`.wrap(TextureWrap::Repeat)`, handy for a long floor from a small tile. With
a spritesheet region, keep `uv` between 0 and 1, so the mesh never shows the
neighboring pictures of the sheet.

## Limits

- One mesh can have up to 16,384 vertices and 65,532 indices; split bigger
  shapes into several meshes.
- Every triangle needs three valid indices, and positions and `uv` values must
  be ordinary numbers (not infinite or NaN); `indexed_triangles` returns an
  error otherwise.
- A mesh cannot show an image larger than the device's maximum texture size
  (`ctx.renderer.max_texture_size()`); sprites can, because they are split
  into tiles. Keep mesh pictures within that size.

**Next:** [Freeing resources](/concepts/resource-lifetime/) explains when and
how to unload what a level used. The [Mesh Basics example](/examples/mesh-basics/)
shows meshes with each kind of picture.
