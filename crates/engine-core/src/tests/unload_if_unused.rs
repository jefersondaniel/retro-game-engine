//! Freeing images only when nothing draws them (ADR 0068): the renderer
//! counts the sprites and meshes drawing each image, sprite region and
//! palette variant, hidden ones too, so `unload_image_if_unused` and its
//! siblings refuse while something draws the resource, and the counts follow
//! every way an item comes, changes source or goes.

use super::*;

fn white_palette() -> Result<Palette> {
    Palette::from_colors(vec![Color::WHITE; 4])
}

fn indexed_data(width: u32, height: u32, index: u8) -> Result<IndexedImageData> {
    IndexedImageData::new(width, height, vec![index; (width * height) as usize])
}

fn rgba(width: u32, height: u32) -> Result<ImageData> {
    ImageData::rgba8(width, height, [255; 4].repeat((width * height) as usize))
}

#[test]
fn an_image_drawn_by_a_hidden_sprite_stays_until_the_sprite_shows_another() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let shown = renderer.create_image_in(atlas, rgba(2, 2)?)?;
    let placeholder = renderer.create_image_in(atlas, rgba(1, 1)?)?;
    let sprite = renderer.create_sprite(SpriteSource::Image(shown), SpriteInit::new(layer))?;
    renderer.update_sprite(sprite, SpriteMutation::new().visible(false))?;

    assert!(
        !renderer.unload_image_if_unused(shown)?,
        "a hidden sprite still draws it"
    );
    assert_eq!(renderer.render_quads().len(), 0);
    renderer.update_sprite(sprite, SpriteMutation::new().visible(true))?;
    assert_eq!(renderer.render_quads().len(), 1, "nothing was removed");

    renderer.update_sprite(
        sprite,
        SpriteMutation::new()
            .source(SpriteSource::Image(placeholder))
            .visible(false),
    )?;
    assert!(renderer.unload_image_if_unused(shown)?);
    assert!(renderer.unload_image_if_unused(shown)?, "gone already");
    renderer.update_sprite(sprite, SpriteMutation::new().visible(true))?;
    assert_eq!(renderer.render_quads().len(), 1, "the sprite is kept");
    assert!(renderer.source_uses_match_items());
    Ok(())
}

#[test]
fn an_indexed_image_stays_while_a_sprite_or_mesh_draws_one_of_its_variants() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let image = renderer.create_indexed_image_in(atlas, indexed_data(2, 2, 1)?)?;
    let other = renderer.create_indexed_image_in(atlas, indexed_data(2, 2, 2)?)?;
    let variant = renderer.palette_variant(image, white_palette()?, MaskPolicy::Opaque)?;
    let unused = renderer.palette_variant(other, white_palette()?, MaskPolicy::Opaque)?;
    let mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(variant),
        unit_quad_geometry()?,
    ))?;

    assert!(!renderer.unload_indexed_image_if_unused(image)?);
    assert!(!renderer.destroy_palette_variant_if_unused(variant)?);
    renderer.update_mesh(
        mesh,
        MeshMutation::new().source(MeshSource::PaletteVariant(unused)),
    )?;
    assert!(!renderer.unload_indexed_image_if_unused(other)?);
    assert!(renderer.unload_indexed_image_if_unused(image)?);
    // Its variant went with it.
    assert!(renderer
        .create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer)
        )
        .is_err());

    renderer.destroy_item(mesh)?;
    assert!(renderer.destroy_palette_variant_if_unused(unused)?);
    assert!(renderer.unload_indexed_image_if_unused(other)?);
    assert!(renderer.source_uses_match_items());
    Ok(())
}

#[test]
fn an_image_stays_while_a_region_of_it_is_drawn() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(rgba(4, 4)?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 2, 2)?)?;
    let sprite =
        renderer.create_sprite(SpriteSource::SpriteRegion(region), SpriteInit::new(layer))?;

    assert!(!renderer.unload_image_if_unused(image)?);
    renderer.destroy_item(sprite)?;
    assert!(renderer.unload_image_if_unused(image)?);
    assert!(renderer.source_uses_match_items());
    Ok(())
}

#[test]
fn counts_follow_items_that_go_with_their_layer_or_their_source() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let kept = renderer.create_layer(LayerConfig::default())?;
    let dropped = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let image = renderer.create_image_in(atlas, rgba(2, 2)?)?;
    let indexed = renderer.create_indexed_image_in(atlas, indexed_data(2, 2, 1)?)?;
    let variant = renderer.palette_variant(indexed, white_palette()?, MaskPolicy::Opaque)?;
    for layer in [kept, dropped] {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
        renderer.create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer),
        )?;
        renderer.create_mesh(MeshInit::new(
            layer,
            MeshSource::Image(image),
            unit_quad_geometry()?,
        ))?;
    }
    assert!(renderer.source_uses_match_items());

    renderer.destroy_layer(dropped)?;
    assert!(renderer.source_uses_match_items());
    // Unloading what is drawn still removes the items drawing it.
    renderer.unload_image(image)?;
    assert!(renderer.source_uses_match_items());
    assert!(renderer
        .unload_indexed_image_if_unused(indexed)
        .is_ok_and(|unloaded| !unloaded));
    renderer.destroy_atlas(atlas)?;
    assert!(renderer.source_uses_match_items());
    assert!(renderer.render_quads().is_empty());
    Ok(())
}
