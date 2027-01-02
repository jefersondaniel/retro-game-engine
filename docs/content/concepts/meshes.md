+++
title = "Draw and deform a mesh"
weight = 150
+++

Turn an eight-pixel tile into a floor that narrows into the distance.
You'll set the outline with four points, repeat the tile across two
triangles and control how quickly the rows get smaller.

## When a sprite is not enough

Use a [sprite](@/concepts/atlases-sprites.md) to move, turn or stretch
a rectangular picture. Use a **mesh** when you need to pull its corners
apart independently. You still choose a layer and get back an `ItemId`.
The renderer keeps the shape until you change or remove it.

## Describing a shape

Start with [Quick Start](@/quick-start/_index.md) at 640 × 360.
In `src/lib.rs`, place this helper below the imports. In `Course::new`,
add `add_floor(ctx.renderer, world)?;` immediately after creating `world`.
Keep the character as a size reference. The loops make a dark tile with
a gold top and left edge, so you don't need a picture file.

<!-- BEGIN COMPILED: tiled-floor -->

```rust
pub fn add_floor(renderer: &mut engine::Renderer, layer: LayerId) -> engine::Result<ItemId> {
    let mut pixels = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            let color = if x == 0 || y == 0 {
                [255, 210, 90, 255]
            } else {
                [25, 45, 80, 255]
            };
            pixels.extend(color);
        }
    }
    let tile = ImageData::rgba8(8, 8, pixels)?.with_filter(TextureFilter::Nearest);
    let image = renderer.create_image(tile)?;
    let corner = |x, y, u, v, depth| MeshVertex::new(vec2(x, y), vec2(u, v), Color::WHITE).w(depth);
    let shape = MeshGeometry::indexed_triangles(
        vec![
            corner(150.0, 0.0, 0.0, 0.0, 4.0),
            corner(250.0, 0.0, 4.0, 0.0, 4.0),
            corner(0.0, 200.0, 0.0, 4.0, 1.0),
            corner(400.0, 200.0, 4.0, 4.0, 1.0),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )?;
    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), shape)
            .position(vec2(200.0, 120.0))
            .wrap(TextureWrap::Repeat),
    )
}
```
<!-- END COMPILED: tiled-floor -->

Run `cargo run --features native`. On the right, check for four columns
and four rows. Count the dark spaces. Only two sides of each tile have
a gold line. The far edge should occupy 100 game pixels and the near
edge 400. If the outline is right but the pattern is wrong, leave the
first two numbers of each corner alone.

```text
              0────────1       y = 0
             /       ╱  \
            /  0 1 2╱    \
           /      ╱       \
          /     ╱  2 1 3   \
         2──────────────────3  y = 200
```

*Local positions before moving the floor. The diagonal joins corners
2 and 1. Both triangles read those same two entries in the list.*

A **vertex** is one entry. The first two numbers give its local position.
Add the mesh position to find it on this untransformed layer. Corner 0
lands at (350, 120). Each group of three **indices** selects three
entries, counting from zero. To check which half you built first, remove
the last three indices and run again. Restore them before continuing.

## Pictures on a mesh

The next two numbers, **u** across and **v** down, select a point in the
picture. From 0 to 1 covers the whole image, whatever its pixel size.
From 0 to 4 covers four copies with `Repeat`. The renderer calculates
the values between corners for each triangle.

Try these changes separately, starting from the original each time.

| Change | What to check |
|---|---|
| Set the third argument of corners 1 and 3 to `2.0`. | Count two wider columns. The outline stays put. |
| Remove `.wrap(TextureWrap::Repeat)`. | The default clamps to the edge. Beyond the first copy the last column or row supplies the color. |
| Use `.wrap(MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge))` and change the fourth argument of both bottom corners to `1.0`. | Look for one strip four tiles across. |

Use an image or a palette variant for repeating art. A sprite sheet
region rejects repeat even with all coordinates in range. It also
rejects UVs outside 0 through 1. Make the tile a separate image if you
need to repeat just that part of a sheet.

Repeating a packed image can require a separate texture. Linear filtering
also needs a copy with a border so samples at a seam can blend with the
opposite edge. Allow room for that copy when
[budgeting textures](@/advanced/batching-performance.md).

## Give the floor perspective

The last number is `w`, a relative depth. Here the far edge is a quarter
as wide as the near one. For a floor of constant real width, treat the
far corners as four times as distant. Give them weight 4 and the near
corners weight 1. The renderer uses the reciprocal of each weight when
blending UVs and colors inside a triangle.

For a comparison, change **only the last argument** of corners 0 and 1
to `1.0`. With equal weights, the halfway point down an outside edge
samples halfway down the picture. With the original weights, halfway
down that edge samples four fifths of the way through the picture.
Use the row spacing and the direction of lines crossing the diagonal
to compare the two. The outline should match exactly.

You supply the projected positions yourself. Weight changes how the
triangles are filled. It won't move a corner or put another item behind
the floor. Use layer priority and `z` for draw order.

## Gradients and light

`Color::WHITE` leaves the source colors alone. To shade the distant
edge, give corners 0 and 1 a darker tint and leave 2 and 3 white.
For a cone of light use one triangle, a white image, a bright tip
and two transparent corners at the base. Choose
[additive blending](@/concepts/blending-clipping.md) to brighten the
scene beneath it.

## Moving shapes

To move the whole floor, keep its ID and change the mesh position.
To animate the surface, use `update_mesh_vertices`. The closure gets
the current vertices in their original order. For example, to switch
perspective while playing, assign the new weight to entries 0 and 1
in a single edit. Keep the original indices.

The [water example](@/examples/mesh-basics.md) uses a different order.
Each column has a top point followed by a bottom point. This helper
belongs beside the game's other functions. Call it from `frame` with
the water ID and elapsed seconds. Don't pass the floor ID. Its first
pair is the entire far edge.

<!-- BEGIN COMPILED: reference-mesh-vertices -->

```rust
/// Wave a water strip built with a top and a bottom vertex per column.
/// `time` counts seconds since the scene started.
pub fn wave_water(ctx: &mut FrameContext<'_>, water: ItemId, time: f32) -> anyhow::Result<()> {
    ctx.renderer.update_mesh_vertices(water, |vertices| {
        for pair in vertices.chunks_exact_mut(2) {
            let x = pair[0].position.x;
            pair[0].position.y = (x * 0.05 + time * 3.0).sin() * 2.0;
        }
    })
}
```
<!-- END COMPILED: reference-mesh-vertices -->

An invalid vertex edit returns an error and leaves the previous shape
in place. The renderer reuses a second buffer for edits once warmed
up. Keeping clones of old geometry can force another allocation.
To add a column or change the triangles, replace the whole shape with
`MeshMutation::new().geometry(...)`. Keep frequently changing water
apart from a large [still layer](@/advanced/batching-performance.md#unchanged-layers-cost-nothing).

## Large pictures on a mesh

If a small test tile works but the real picture disappears, check
`ctx.renderer.max_texture_size()` against both dimensions. A sprite
can be cut into pieces. A mesh triangle can cross those cuts anywhere,
so the renderer skips an oversized source and warns once for that mesh.

Resize the file before shipping, divide the surface into separate
meshes with smaller images, or fit the image while loading. For the
last option, put this helper beside `add_floor`. Request your file
with `ctx.assets.load::<ImageData>(path)` in `new` and keep the handle.
Call the helper during loading until it returns `Some(image)`, then
use that image instead of building the tile. Stop calling it once
you have the image or you'll keep creating more images.

<!-- BEGIN COMPILED: reference-shrink-filter -->

```rust
/// Turn loaded pixels into an image a mesh can draw on this device.
/// Returns `None` while the file is still loading.
pub fn mesh_image(
    ctx: &mut FrameContext<'_>,
    pixels: Handle<ImageData>,
) -> anyhow::Result<Option<Image>> {
    let data = match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => return Ok(None),
        AssetReadiness::Failed(error) => anyhow::bail!("background failed to load: {error}"),
        AssetReadiness::Ready(data) => data,
    };
    let max_side = ctx.renderer.max_texture_size();
    let fitted = data.shrunk_to_fit(max_side, ShrinkFilter::Average)?;
    Ok(Some(ctx.renderer.create_image(fitted)?))
}
```
<!-- END COMPILED: reference-shrink-filter -->

`Average` blends pixels when reducing the image. Try `Nearest` to keep
hard edges. The UVs still cover the same fraction of the picture.
Indexed images have their own `IndexedImageData::shrunk_to_fit`.

## Limits

[Geometry creation](@/reference/mesh-geometry.md) needs at least one
triangle. Supply complete triples of valid indices, finite positions
and UVs, and finite weights greater than zero. Split a larger surface
before it exceeds 16,384 vertices or 65,532 indices per mesh.
When leaving the scene, [release its resources](@/concepts/resource-lifetime.md).
