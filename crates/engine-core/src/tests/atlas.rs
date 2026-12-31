//! Game-created atlases pack images into shared pages (ADR 0043).
//!
//! Exercise extraction without a GPU: images get their own texture unless
//! created in an atlas, each atlas packs full-color and indexed images into
//! pages of its own, destroying an atlas removes what it holds and releases
//! its textures, and meshes sample a standalone copy whenever the page around
//! their image would show.

use super::*;

/// The page side under default caps (`atlas_pages::ATLAS_PAGE_SIZE`).
const PAGE: u32 = 2048;

fn white_palette() -> Result<Palette> {
    Palette::from_colors(vec![Color::WHITE; 4])
}

fn variant(renderer: &mut Renderer, image: IndexedImage) -> Result<PaletteVariant> {
    renderer.palette_variant(image, white_palette()?, MaskPolicy::Opaque)
}

fn indexed_data(width: u32, height: u32, index: u8) -> Result<IndexedImageData> {
    IndexedImageData::new(width, height, vec![index; (width * height) as usize])
}

fn rgba(width: u32, height: u32, texel: [u8; 4]) -> Result<ImageData> {
    ImageData::rgba8(width, height, texel.repeat((width * height) as usize))
}

fn indices(texture: &RenderTexture) -> &IndexTextureSnapshot {
    let RenderTexture::Indexed { indices, .. } = texture else {
        panic!("expected an indexed texture");
    };
    indices
}

fn snapshot(texture: &RenderTexture) -> &ImageSnapshot {
    let RenderTexture::Image { snapshot, .. } = texture else {
        panic!("expected an image texture");
    };
    snapshot
}

fn released(renderer: &mut Renderer) -> Vec<u64> {
    let mut ids = Vec::new();
    host::take_released_textures(renderer, &mut ids);
    ids
}

#[test]
fn images_get_their_own_texture_unless_created_in_an_atlas() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let a = renderer.create_indexed_image(indexed_data(2, 2, 1)?)?;
    let b = renderer.create_indexed_image(indexed_data(3, 1, 2)?)?;
    let c = renderer.create_image(rgba(2, 2, [255; 4])?)?;
    for source in [variant(&mut renderer, a)?, variant(&mut renderer, b)?] {
        renderer.create_sprite(SpriteSource::PaletteVariant(source), SpriteInit::new(layer))?;
    }
    renderer.create_sprite(SpriteSource::Image(c), SpriteInit::new(layer))?;

    let quads = renderer.render_quads();

    let (a, b) = (indices(&quads[0].texture), indices(&quads[1].texture));
    assert_ne!(a.id, b.id);
    assert_eq!((a.width, a.height), (2, 2));
    assert_eq!(quads[1].source_rect, SpriteRegionRect::new(0, 0, 3, 1)?);
    assert_eq!(snapshot(&quads[2].texture).width, 2);
    Ok(())
}

#[test]
fn images_in_one_atlas_share_a_page_per_kind() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let red = renderer.create_image_in(atlas, rgba(2, 2, [255, 0, 0, 255])?)?;
    let blue = renderer.create_image_in(atlas, rgba(3, 1, [0, 0, 255, 255])?)?;
    let a = renderer.create_indexed_image_in(atlas, indexed_data(2, 2, 1)?)?;
    let b = renderer.create_indexed_image_in(atlas, indexed_data(3, 1, 2)?)?;
    for image in [red, blue] {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }
    for image in [a, b] {
        let source = variant(&mut renderer, image)?;
        renderer.create_sprite(SpriteSource::PaletteVariant(source), SpriteInit::new(layer))?;
    }

    let quads = renderer.render_quads();

    let (red, blue) = (snapshot(&quads[0].texture), snapshot(&quads[1].texture));
    assert_eq!(red.id, blue.id);
    assert_eq!(red.width, PAGE);
    assert_ne!(quads[0].source_rect, quads[1].source_rect);
    let rect = quads[1].source_rect;
    let start = ((rect.y * PAGE + rect.x) * 4) as usize;
    assert_eq!(
        &blue.pixels.read()[start..start + 12],
        [0, 0, 255, 255].repeat(3)
    );

    let (a, b) = (indices(&quads[2].texture), indices(&quads[3].texture));
    assert_eq!(a.id, b.id);
    assert_ne!(a.id, red.id);
    let rect = quads[3].source_rect;
    let start = (rect.y * PAGE + rect.x) as usize;
    assert_eq!(&b.indices.read()[start..start + 3], &[2, 2, 2]);
    Ok(())
}

#[test]
fn images_in_different_atlases_never_share_a_page() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    for _ in 0..2 {
        let atlas = renderer.create_atlas()?;
        let image = renderer.create_image_in(atlas, rgba(1, 1, [255; 4])?)?;
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }

    let quads = renderer.render_quads();

    assert_ne!(
        snapshot(&quads[0].texture).id,
        snapshot(&quads[1].texture).id
    );
    Ok(())
}

#[test]
fn an_image_too_large_for_a_page_gets_its_own_texture_in_the_atlas() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(16, 16),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    // 15 + a gutter on each side does not fit a 16-texel page.
    let wide = renderer.create_image_in(atlas, rgba(15, 1, [9; 4])?)?;
    renderer.create_sprite(SpriteSource::Image(wide), SpriteInit::new(layer))?;

    let quads = renderer.render_quads();
    let own = snapshot(&quads[0].texture).id;
    assert_eq!(snapshot(&quads[0].texture).width, 15);

    renderer.destroy_atlas(atlas)?;
    assert!(released(&mut renderer).contains(&own));
    assert!(renderer.render_quads().is_empty());
    Ok(())
}

#[test]
fn destroying_an_atlas_removes_what_it_holds_and_releases_its_pages() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let level = renderer.create_atlas()?;
    let kept = renderer.create_atlas()?;
    let image = renderer.create_image_in(level, rgba(2, 2, [255; 4])?)?;
    let indexed = renderer.create_indexed_image_in(level, indexed_data(2, 2, 1)?)?;
    let source = variant(&mut renderer, indexed)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
    let other = renderer.create_image_in(kept, rgba(1, 1, [255; 4])?)?;
    let sprites = [
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?,
        renderer.create_sprite(SpriteSource::PaletteVariant(source), SpriteInit::new(layer))?,
        renderer.create_sprite(SpriteSource::SpriteRegion(region), SpriteInit::new(layer))?,
    ];
    let mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;
    renderer.create_sprite(SpriteSource::Image(other), SpriteInit::new(layer))?;
    let pages: Vec<u64> = renderer
        .render_primitives()
        .iter()
        .map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => match &quad.texture {
                RenderTexture::Image { snapshot, .. } => snapshot.id,
                RenderTexture::Indexed { indices, .. } => indices.id,
                _ => panic!("unexpected texture"),
            },
            RenderPrimitive::Mesh(mesh) => snapshot(&mesh.texture).id,
        })
        .collect();
    released(&mut renderer);

    renderer.destroy_atlas(level)?;

    let freed = released(&mut renderer);
    assert!(freed.contains(&pages[0]), "the full-color page");
    assert!(freed.contains(&pages[1]), "the indexed page");
    assert!(
        !freed.contains(pages.last().unwrap()),
        "the other atlas's page"
    );
    assert!(renderer.image_status(image).is_err());
    assert!(renderer.sprite_region_rect(region).is_err());
    assert!(renderer
        .palette_variant(indexed, white_palette()?, MaskPolicy::Opaque)
        .is_err());
    for sprite in sprites {
        assert!(renderer
            .update_sprite(sprite, SpriteMutation::new())
            .is_err());
    }
    assert!(renderer.update_mesh(mesh, MeshMutation::new()).is_err());
    assert_eq!(
        renderer.render_quads().len(),
        1,
        "the other atlas still draws"
    );
    Ok(())
}

#[test]
fn destroying_twice_is_a_no_op_and_a_destroyed_atlas_is_stale() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    renderer.destroy_atlas(atlas)?;
    renderer.destroy_atlas(atlas)?;

    let error = renderer
        .create_image_in(atlas, rgba(1, 1, [0; 4])?)
        .expect_err("destroyed atlas");
    assert_eq!(
        error.downcast_ref::<StaleHandle>().map(|stale| stale.kind),
        Some(HandleKind::Atlas)
    );
    assert!(renderer
        .create_indexed_image_in(atlas, indexed_data(1, 1, 0)?)
        .is_err());
    Ok(())
}

#[test]
fn unloading_one_image_keeps_the_rest_and_an_emptied_page_is_released() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let first = renderer.create_image_in(atlas, rgba(1, 1, [255; 4])?)?;
    let second = renderer.create_image_in(atlas, rgba(1, 1, [128; 4])?)?;
    renderer.create_sprite(SpriteSource::Image(second), SpriteInit::new(layer))?;
    let page = snapshot(&renderer.render_quads()[0].texture).id;
    released(&mut renderer);

    renderer.unload_image(first)?;
    assert!(!released(&mut renderer).contains(&page));
    assert_eq!(renderer.render_quads().len(), 1);

    renderer.unload_image(second)?;
    assert!(released(&mut renderer).contains(&page));
    // An empty atlas takes new images on a new page.
    let third = renderer.create_image_in(atlas, rgba(1, 1, [255; 4])?)?;
    renderer.create_sprite(SpriteSource::Image(third), SpriteInit::new(layer))?;
    assert_ne!(snapshot(&renderer.render_quads()[0].texture).id, page);
    Ok(())
}

#[test]
fn an_atlas_counts_its_pages_and_reuses_the_cell_an_image_leaves() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(64, 64),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let atlas = renderer.create_atlas()?;
    assert_eq!(renderer.atlas_memory(atlas)?, AtlasMemory::default());
    let first = renderer.create_indexed_image_in(atlas, indexed_data(10, 10, 1)?)?;
    let second = renderer.create_image_in(atlas, rgba(10, 10, [9; 4])?)?;
    // One 64-wide page of each kind, 64 rows each: one byte an index, four a colour.
    let pages = 64 * 64 + 64 * 64 * 4;
    let made = renderer.atlas_memory(atlas)?;
    assert_eq!(made.page_bytes, pages);
    assert!(
        made.cell_bytes >= 12 * 12 * 5,
        "each cell with its gutter: {made:?}"
    );
    assert_eq!(made.standalone_bytes, 0);

    renderer.unload_indexed_image(first)?;
    let third = renderer.create_indexed_image_in(atlas, indexed_data(10, 10, 2)?)?;
    assert_eq!(
        renderer.atlas_memory(atlas)?,
        made,
        "the third took the first's cell"
    );

    // 63 + a gutter on each side does not fit a 64-texel page.
    let wide = renderer.create_indexed_image_in(atlas, indexed_data(63, 2, 3)?)?;
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, 63 * 2);
    assert_eq!(renderer.atlas_memory(atlas)?.total_bytes(), pages + 63 * 2);
    renderer.unload_indexed_image(wide)?;
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, 0);

    renderer.unload_indexed_image(third)?;
    renderer.unload_image(second)?;
    assert_eq!(renderer.atlas_memory(atlas)?, AtlasMemory::default());
    renderer.destroy_atlas(atlas)?;
    assert!(
        renderer.atlas_memory(atlas).is_err(),
        "a destroyed atlas is stale"
    );
    Ok(())
}

#[test]
fn unloading_an_image_of_its_own_releases_its_texture() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(rgba(1, 1, [255; 4])?)?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let id = snapshot(&renderer.render_quads()[0].texture).id;

    renderer.unload_image(image)?;

    assert_eq!(released(&mut renderer), [id]);
    Ok(())
}

#[test]
fn sprite_regions_of_a_packed_image_sample_its_place_in_the_page() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    renderer.create_image_in(atlas, rgba(5, 5, [0; 4])?)?;
    let image = renderer.create_image_in(atlas, rgba(4, 2, [7; 4])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(2, 1, 2, 1)?)?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.create_sprite(SpriteSource::SpriteRegion(region), SpriteInit::new(layer))?;

    let quads = renderer.render_quads();

    let whole = quads[0].source_rect;
    assert_eq!((whole.width, whole.height), (4, 2));
    assert_eq!(
        quads[1].source_rect,
        SpriteRegionRect::new(whole.x + 2, whole.y + 1, 2, 1)?
    );
    assert_eq!(
        snapshot(&quads[0].texture).id,
        snapshot(&quads[1].texture).id
    );
    Ok(())
}

#[test]
fn meshes_inside_their_image_sample_the_page() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let indexed = renderer.create_indexed_image_in(atlas, indexed_data(4, 2, 1)?)?;
    let source = variant(&mut renderer, indexed)?;
    let image = renderer.create_image_in(atlas, rgba(4, 2, [5; 4])?)?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(source),
        unit_quad_geometry()?,
    ))?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;

    let primitives = renderer.render_primitives();

    for primitive in &primitives {
        let RenderPrimitive::Mesh(mesh) = primitive else {
            panic!("expected a mesh");
        };
        let (width, height) = match &mesh.texture {
            RenderTexture::Image { snapshot, .. } => (snapshot.width, snapshot.height),
            RenderTexture::Indexed { indices, .. } => (indices.width, indices.height),
            _ => panic!("unexpected texture"),
        };
        // A page is as wide as the page size, and only as tall as needed.
        assert_eq!(width, PAGE);
        assert!(height < PAGE);
        let (width, height) = (width as f32, height as f32);
        // Each image sits inside a one-texel gutter at its page's corner.
        assert_eq!(mesh.vertex(0).uv, vec2(1.0 / width, 1.0 / height));
        assert_eq!(mesh.vertex(3).uv, vec2(5.0 / width, 3.0 / height));
    }
    Ok(())
}

#[test]
fn repeating_or_overreaching_meshes_sample_a_standalone_copy() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let indexed = renderer.create_indexed_image_in(atlas, indexed_data(4, 2, 3)?)?;
    let source = variant(&mut renderer, indexed)?;
    let image = renderer.create_image_in(atlas, rgba(4, 2, [6; 4])?)?;
    let overreaching = quad_geometry_with_uvs([
        vec2(-0.5, 0.0),
        vec2(1.0, 0.0),
        vec2(-0.5, 1.0),
        vec2(1.0, 1.0),
    ])?;
    let repeating = renderer.create_mesh(
        MeshInit::new(
            layer,
            MeshSource::PaletteVariant(source),
            unit_quad_geometry()?,
        )
        .wrap(TextureWrap::Repeat),
    )?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(source),
        overreaching.clone(),
    ))?;
    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .wrap(TextureWrap::Repeat),
    )?;
    renderer.create_mesh(MeshInit::new(layer, MeshSource::Image(image), overreaching))?;

    let primitives = renderer.render_primitives();

    let meshes = primitives
        .iter()
        .map(|primitive| {
            let RenderPrimitive::Mesh(mesh) = primitive else {
                panic!("expected meshes");
            };
            assert_eq!(mesh.vertex(1).uv, vec2(1.0, 0.0));
            mesh
        })
        .collect::<Vec<_>>();
    let copy = indices(&meshes[0].texture);
    assert_eq!((copy.width, copy.height), (4, 2));
    assert_eq!(copy.indices.read().as_ref(), &[3; 8]);
    let color_copy = snapshot(&meshes[2].texture);
    assert_eq!((color_copy.width, color_copy.height), (4, 2));
    assert_eq!(color_copy.pixels.read().as_ref(), [6; 32].as_slice());
    // Meshes of one image share its one copy, frame after frame.
    assert_eq!(copy.id, indices(&meshes[1].texture).id);
    assert_eq!(color_copy.id, snapshot(&meshes[3].texture).id);
    assert_eq!(meshes[0].item, repeating);
    let again = renderer.render_primitives();
    let RenderPrimitive::Mesh(mesh) = &again[0] else {
        panic!("expected a mesh");
    };
    assert_eq!(indices(&mesh.texture).id, copy.id);
    Ok(())
}

#[test]
fn images_loaded_into_an_atlas_are_packed_when_they_arrive() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let packed = assets.load_image_in(atlas, "coin.png");
    assert_eq!(assets.load_image_in(atlas, "coin.png"), packed);
    let alone = assets.load_image("coin.png");
    assert_ne!(alone, packed, "an atlas gets its own image for a path");
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(packed), SpriteInit::new(layer))?;

    for _ in 0..2 {
        let request = channels.requests.recv().expect("request");
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(rgba(3, 3, [255; 4])?)),
        })?;
    }
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;

    let quads = renderer.render_quads();
    assert_eq!(snapshot(&quads[0].texture).width, PAGE);
    assert_eq!((quads[0].source_rect.x, quads[0].source_rect.y), (1, 1));

    renderer.destroy_atlas(atlas)?;
    assert!(renderer.image_status(packed).is_err());
    assert_eq!(renderer.image_status(alone)?, ResourceStatus::Ready);
    Ok(())
}
