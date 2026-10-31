//! Small indexed images share index atlas pages (ADR 0030).
//!
//! Exercise extraction without a GPU: sprites of small images sample one page,
//! large images keep their own texture, pages free when emptied, and meshes
//! sample a standalone copy whenever the page around their image would show.

use super::*;

/// The page side under default caps (`index_atlas::ATLAS_PAGE_SIZE`).
const ATLAS_PAGE_SIZE_FOR_TESTS: u32 = 2048;

fn indexed(renderer: &mut Renderer, width: u32, height: u32, index: u8) -> Result<PaletteVariant> {
    let image = renderer.create_indexed_image(IndexedImageData::new(
        width,
        height,
        vec![index; (width * height) as usize],
    )?)?;
    renderer.palette_variant(
        image,
        Palette::from_colors(vec![Color::WHITE; 4])?,
        MaskPolicy::Opaque,
    )
}

fn indices(texture: &RenderTexture) -> &IndexTextureSnapshot {
    let RenderTexture::Indexed { indices, .. } = texture else {
        panic!("expected an indexed texture");
    };
    indices
}

#[test]
fn small_images_share_a_page_and_large_ones_keep_their_own_texture() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let a = indexed(&mut renderer, 2, 2, 1)?;
    let b = indexed(&mut renderer, 3, 1, 2)?;
    let large = indexed(&mut renderer, 600, 1, 3)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    for variant in [a, b, large] {
        renderer.create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer),
        )?;
    }

    let quads = renderer.render_quads();

    let [a, b, large] = [&quads[0], &quads[1], &quads[2]];
    assert_eq!(indices(&a.texture).id, indices(&b.texture).id);
    assert_eq!(indices(&a.texture).width, ATLAS_PAGE_SIZE_FOR_TESTS);
    assert_ne!(a.source_rect, b.source_rect);
    let page = indices(&b.texture);
    let start = (b.source_rect.y * page.width + b.source_rect.x) as usize;
    assert_eq!(&page.indices[start..start + 3], &[2, 2, 2]);
    assert_eq!(
        (indices(&large.texture).width, large.source_rect.x),
        (600, 0)
    );
    Ok(())
}

#[test]
fn a_page_whose_images_are_all_unloaded_is_freed() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let first = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let variant = renderer.palette_variant(
        first,
        Palette::from_colors(vec![Color::WHITE])?,
        MaskPolicy::Opaque,
    )?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;
    let first_page = indices(&renderer.render_quads()[0].texture).id;

    renderer.unload_indexed_image(first)?;
    let second = indexed(&mut renderer, 1, 1, 0)?;
    renderer.create_sprite(SpriteSource::PaletteVariant(second), SpriteInit::new(layer))?;

    assert_ne!(indices(&renderer.render_quads()[0].texture).id, first_page);
    Ok(())
}

#[test]
fn meshes_inside_their_image_sample_the_page() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let variant = indexed(&mut renderer, 4, 2, 1)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(variant),
        unit_quad_geometry()?,
    ))?;

    let primitives = renderer.render_primitives();

    let RenderPrimitive::Mesh(mesh) = &primitives[0] else {
        panic!("expected a mesh");
    };
    let page = indices(&mesh.texture);
    assert_eq!(page.width, ATLAS_PAGE_SIZE_FOR_TESTS);
    let size = page.width as f32;
    // The image sits inside a one-texel gutter at the page's corner.
    assert_eq!(mesh.vertices[0].uv, vec2(1.0 / size, 1.0 / size));
    assert_eq!(mesh.vertices[3].uv, vec2(5.0 / size, 3.0 / size));
    Ok(())
}

#[test]
fn repeating_or_overreaching_meshes_sample_a_standalone_copy() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let variant = indexed(&mut renderer, 4, 2, 3)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let repeating = renderer.create_mesh(
        MeshInit::new(
            layer,
            MeshSource::PaletteVariant(variant),
            unit_quad_geometry()?,
        )
        .wrap(TextureWrap::Repeat),
    )?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(variant),
        quad_geometry_with_uvs([
            vec2(-0.5, 0.0),
            vec2(1.0, 0.0),
            vec2(-0.5, 1.0),
            vec2(1.0, 1.0),
        ])?,
    ))?;

    let primitives = renderer.render_primitives();

    let copies = primitives
        .iter()
        .map(|primitive| {
            let RenderPrimitive::Mesh(mesh) = primitive else {
                panic!("expected meshes");
            };
            let copy = indices(&mesh.texture);
            assert_eq!((copy.width, copy.height), (4, 2));
            assert_eq!(copy.indices.as_ref(), &[3; 8]);
            assert_eq!(mesh.vertices[1].uv, vec2(1.0, 0.0));
            (mesh.item, copy.id)
        })
        .collect::<Vec<_>>();
    // Both meshes share the image's one copy, frame after frame.
    assert_eq!(copies[0].1, copies[1].1);
    assert_eq!(copies[0].0, repeating);
    let again = renderer.render_primitives();
    let RenderPrimitive::Mesh(mesh) = &again[0] else {
        panic!("expected a mesh");
    };
    assert_eq!(indices(&mesh.texture).id, copies[0].1);
    Ok(())
}
