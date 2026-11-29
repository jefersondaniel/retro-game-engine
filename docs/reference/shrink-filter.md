+++
title = "ShrinkFilter"
+++

`ShrinkFilter` chooses how `ImageData::shrunk_to_fit` turns several pixels
into one when a game shrinks an image. The engine never shrinks images by
itself; a game calls `shrunk_to_fit` when an image must fit a size, most
often `ctx.renderer.max_texture_size()` for a picture a mesh draws. Meshes
draw nothing from an image larger than that limit.

`Average` blends the pixels each new pixel covers, which suits painted and
photographic pictures. `Nearest` copies one original pixel, which keeps
pixel-art edges and exact colors. `IndexedImageData::shrunk_to_fit` always
works like `Nearest`, because palette indices cannot be averaged.

## Use it

The function waits for pixels loaded with `ctx.assets.load::<ImageData>`,
shrinks them only if this device needs it, and creates the image. Shrinking
a large picture takes a moment, so call it on a loading screen.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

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

<!-- API: engine::ShrinkFilter -->

## Continue

Related types: [ImageData](@/reference/image-data.md), [IndexedImageData](@/reference/indexed-image-data.md), [MeshSource](@/reference/mesh-source.md).

[Meshes](@/concepts/meshes.md#large-pictures-on-a-mesh) explains the texture size
limit and the ways around it.
