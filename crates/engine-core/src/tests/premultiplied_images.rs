//! Images and bitmap font pages whose colors are already multiplied by their
//! alpha (ADR 0062), and images that choose their own filter.
//!
//! Exercise extraction without a GPU: what each draw tells the shader about
//! its texels, whether the image has a texture of its own or shares an atlas
//! page with straight images, and that pixels the engine copies or shrinks
//! keep their kind.

use super::*;

/// Half-transparent red, premultiplied: 255 × 128 / 255.
const HALF_RED: [u8; 4] = [128, 0, 0, 128];
const OPAQUE_BLUE: [u8; 4] = [0, 0, 255, 255];

fn filled(width: u32, height: u32, texel: [u8; 4]) -> Vec<u8> {
    texel.repeat((width * height) as usize)
}

fn sampling(texture: &RenderTexture) -> (TextureFilter, AlphaMode) {
    match texture {
        RenderTexture::Image { filter, alpha, .. }
        | RenderTexture::BitmapFontPage { filter, alpha, .. } => (*filter, *alpha),
        other => panic!("expected an image or a bitmap font page: {other:?}"),
    }
}

#[test]
fn an_image_draws_with_its_own_alpha_mode_and_filter() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let premultiplied = renderer.create_image(
        ImageData::premultiplied_rgba8(2, 2, filled(2, 2, HALF_RED))?
            .with_filter(TextureFilter::Linear),
    )?;
    let straight = renderer.create_image(ImageData::rgba8(2, 2, filled(2, 2, OPAQUE_BLUE))?)?;
    for image in [premultiplied, straight] {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }

    let quads = renderer.render_quads();

    assert_eq!(
        sampling(&quads[0].texture),
        (TextureFilter::Linear, AlphaMode::Premultiplied)
    );
    assert_eq!(
        sampling(&quads[1].texture),
        (TextureFilter::Nearest, AlphaMode::Straight),
        "an image says nothing: straight and nearest, as before"
    );
    Ok(())
}

#[test]
fn images_of_both_alpha_modes_share_an_atlas_page_and_keep_their_own() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let premultiplied = renderer.create_image_in(
        atlas,
        ImageData::premultiplied_rgba8(2, 2, filled(2, 2, HALF_RED))?
            .with_filter(TextureFilter::Linear),
    )?;
    let straight =
        renderer.create_image_in(atlas, ImageData::rgba8(3, 1, filled(3, 1, OPAQUE_BLUE))?)?;
    // A host may hold the page once for each: both are asked for.
    for image in [premultiplied, straight] {
        renderer.prewarm(&SpriteSource::Image(image));
    }
    assert_eq!(renderer.render_quads().len(), 2, "a prewarm for each mode");

    for image in [premultiplied, straight] {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }

    let quads = renderer.render_quads();

    let page = |quad: &RenderQuad| match &quad.texture {
        RenderTexture::Image { snapshot, .. } => snapshot.id,
        other => panic!("expected an image: {other:?}"),
    };
    assert_eq!(page(&quads[0]), page(&quads[1]), "one page");
    assert_eq!(
        sampling(&quads[0].texture),
        (TextureFilter::Linear, AlphaMode::Premultiplied)
    );
    assert_eq!(
        sampling(&quads[1].texture),
        (TextureFilter::Nearest, AlphaMode::Straight)
    );
    // Copied out of the page, the pixels keep their kind and filter.
    let copied = renderer.image_ready_data(premultiplied).expect("ready");
    assert_eq!(copied.alpha_mode(), AlphaMode::Premultiplied);
    assert_eq!(copied.filter(), TextureFilter::Linear);
    assert_eq!(copied.pixels(), filled(2, 2, HALF_RED).as_slice());
    Ok(())
}

#[test]
fn shrinking_premultiplied_pixels_averages_them_as_they_are() -> Result<()> {
    // One opaque white texel and one fully transparent texel, which
    // premultiplied is all zero: their average is half-transparent white,
    // premultiplied, so half of each channel.
    let data = ImageData::premultiplied_rgba8(2, 1, [[255; 4], [0; 4]].concat())?
        .with_filter(TextureFilter::Linear);
    let shrunk = data.shrunk_to_fit(1, ShrinkFilter::Average)?;
    assert_eq!(shrunk.alpha_mode(), AlphaMode::Premultiplied);
    assert_eq!(shrunk.filter(), TextureFilter::Linear);
    let texel = shrunk.pixels();
    assert!(
        texel.iter().all(|channel| channel.abs_diff(128) <= 1),
        "{texel:?}"
    );
    // The same texels read as straight colors: transparent texels don't
    // darken, so the color stays white and only alpha halves.
    let straight = ImageData::rgba8(2, 1, [[255; 4], [0; 4]].concat())?;
    let texel = straight
        .shrunk_to_fit(1, ShrinkFilter::Average)?
        .pixels()
        .to_vec();
    assert_eq!(texel[..3], [255; 3]);
    assert!(texel[3].abs_diff(128) <= 1, "{texel:?}");
    Ok(())
}

#[test]
fn a_premultiplied_bitmap_font_page_draws_as_one() -> Result<()> {
    let page = BitmapFontPageData::premultiplied_rgba(
        BitmapFontPageId::new(0),
        uvec2(2, 1),
        [HALF_RED, OPAQUE_BLUE].concat(),
    )?;
    assert_eq!(page.alpha_mode(), AlphaMode::Premultiplied);
    let data = BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1))
        .default_advance_px(2.0)
        .space_advance_px(2.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(0, 0, 2, 1)?)
                .advance_px(2.0),
        )
        .build()?;
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(data)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(1)
            .options(TextOptions::default().filter(TextureFilter::Linear)),
    )?;

    let quads = renderer.render_quads();

    assert_eq!(
        sampling(&quads[0].texture),
        (TextureFilter::Linear, AlphaMode::Premultiplied)
    );
    Ok(())
}
