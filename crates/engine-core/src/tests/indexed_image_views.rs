//! Indexed images created from a view of the caller's buffer, or with a
//! largest index the caller gives (ADR 0091).
//!
//! Exercise extraction without a GPU: what a sprite of each image draws is
//! read through its quad's index texture and palette row, as the palette
//! lookup shader would, so two ways of creating an image can be compared
//! pixel for pixel, in an atlas page and with a texture of their own.

use super::*;

/// A 4 x 2 image whose largest index is 3, with every index from 0 to 3.
const WIDTH: u32 = 4;
const HEIGHT: u32 = 2;
const PIXELS: [u8; 8] = [0, 3, 1, 2, 3, 0, 2, 1];
const LARGEST: u8 = 3;

fn palette(colors: usize) -> Result<Palette> {
    let colors: Vec<Color> = (0..colors)
        .map(|index| Color::rgb(index as f32 / 8.0, 1.0, 0.5))
        .collect();
    Palette::from_colors(colors)
}

/// Where an image is created, for tests that try each.
#[derive(Clone, Copy, Debug)]
enum Place {
    Own,
    Atlas(Atlas),
}

fn create_from_data(
    renderer: &mut Renderer,
    place: Place,
    data: IndexedImageData,
) -> Result<IndexedImage> {
    match place {
        Place::Own => renderer.create_indexed_image(data),
        Place::Atlas(atlas) => renderer.create_indexed_image_in(atlas, data),
    }
}

fn create_from_view(
    renderer: &mut Renderer,
    place: Place,
    view: IndexedImageView<'_>,
) -> Result<IndexedImage> {
    match place {
        Place::Own => renderer.create_indexed_image_from_view(view),
        Place::Atlas(atlas) => renderer.create_indexed_image_in_from_view(atlas, view),
    }
}

/// The RGBA8 texel every pixel of `image` draws with `palette`, row by row,
/// looked up as the shader does: the pixel's index in its texture, then that
/// index's texel in the variant's palette row.
fn drawn(
    renderer: &mut Renderer,
    image: IndexedImage,
    palette: Palette,
    policy: MaskPolicy,
) -> Result<Vec<[u8; 4]>> {
    let variant = renderer.palette_variant(image, palette, policy)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;
    let quads = renderer.render_quads();
    renderer.destroy_item(sprite)?;
    let [quad] = quads.as_slice() else {
        panic!("expected one quad, got {}", quads.len());
    };
    let RenderTexture::Indexed {
        indices,
        palette,
        palette_row,
    } = &quad.texture
    else {
        panic!("expected an indexed texture");
    };
    let rect = quad.source_rect;
    let mut texels = Vec::new();
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let index = indices.indices.read()[(y * indices.width + x) as usize] as u32;
            let start = ((*palette_row * PALETTE_PAGE_SIZE + index) * 4) as usize;
            let texel = &palette.pixels[start..start + 4];
            texels.push([texel[0], texel[1], texel[2], texel[3]]);
        }
    }
    Ok(texels)
}

fn palette_error(
    renderer: &mut Renderer,
    image: IndexedImage,
    colors: usize,
    policy: MaskPolicy,
) -> String {
    renderer
        .palette_variant(image, palette(colors).unwrap(), policy)
        .expect_err("the palette is too short")
        .to_string()
}

#[test]
fn a_given_largest_index_draws_and_checks_palettes_as_a_found_one() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    for place in [Place::Own, Place::Atlas(atlas)] {
        let found = create_from_data(
            &mut renderer,
            place,
            IndexedImageData::new(WIDTH, HEIGHT, PIXELS.to_vec())?,
        )?;
        let given = create_from_data(
            &mut renderer,
            place,
            IndexedImageData::new(WIDTH, HEIGHT, PIXELS.to_vec())?.with_largest_index(LARGEST),
        )?;
        let viewed = create_from_view(
            &mut renderer,
            place,
            IndexedImageView::new(WIDTH, HEIGHT, &PIXELS)?.with_largest_index(LARGEST),
        )?;
        for policy in [MaskPolicy::Opaque, MaskPolicy::Index0Transparent] {
            let expected = drawn(&mut renderer, found, palette(4)?, policy)?;
            assert_eq!(expected.len(), PIXELS.len());
            for image in [given, viewed] {
                assert_eq!(
                    drawn(&mut renderer, image, palette(4)?, policy)?,
                    expected,
                    "{place:?} {policy:?}"
                );
                assert_eq!(
                    palette_error(&mut renderer, image, 3, policy),
                    palette_error(&mut renderer, found, 3, policy),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn a_largest_index_given_too_high_only_makes_the_palette_check_stricter() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let found =
        renderer.create_indexed_image_from_view(IndexedImageView::new(WIDTH, HEIGHT, &PIXELS)?)?;
    let high = renderer.create_indexed_image_from_view(
        IndexedImageView::new(WIDTH, HEIGHT, &PIXELS)?.with_largest_index(5),
    )?;

    // Four colors cover every pixel, but not the index given.
    drawn(&mut renderer, found, palette(4)?, MaskPolicy::Opaque)?;
    assert_eq!(
        palette_error(&mut renderer, high, 4, MaskPolicy::Opaque),
        "indexed image references palette index 5, but palette has 4 colors",
    );
    assert_eq!(
        drawn(&mut renderer, high, palette(6)?, MaskPolicy::Opaque)?,
        drawn(&mut renderer, found, palette(6)?, MaskPolicy::Opaque)?,
    );

    // An image of index 0 alone takes any palette when 0 is transparent,
    // unless it says it holds a higher index.
    let zeros = [0; 4];
    let blank = renderer.create_indexed_image_from_view(IndexedImageView::new(2, 2, &zeros)?)?;
    let said = renderer.create_indexed_image_from_view(
        IndexedImageView::new(2, 2, &zeros)?.with_largest_index(1),
    )?;
    drawn(
        &mut renderer,
        blank,
        palette(1)?,
        MaskPolicy::Index0Transparent,
    )?;
    palette_error(&mut renderer, said, 1, MaskPolicy::Index0Transparent);

    // Updating a variant checks the new palette against the same value.
    let variant = renderer.palette_variant(high, palette(6)?, MaskPolicy::Opaque)?;
    assert_eq!(
        renderer
            .update_palette_variant(variant, palette(4)?)
            .unwrap_err()
            .to_string(),
        "indexed image references palette index 5, but palette has 4 colors",
    );
    Ok(())
}

#[test]
fn a_shrunk_copy_keeps_the_largest_index_given() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let data = IndexedImageData::new(WIDTH, HEIGHT, PIXELS.to_vec())?.with_largest_index(5);
    let shrunk = renderer.create_indexed_image(data.shrunk_to_fit(2)?)?;
    assert_eq!(
        palette_error(&mut renderer, shrunk, 4, MaskPolicy::Opaque),
        "indexed image references palette index 5, but palette has 4 colors",
    );
    Ok(())
}

/// The value is trusted in every build: the pixels past the palette draw as
/// the transparent black every palette row holds past its palette's end.
#[test]
fn a_largest_index_given_too_low_draws_transparent_black_past_the_palette() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    for place in [Place::Own, Place::Atlas(atlas)] {
        let view = IndexedImageView::new(WIDTH, HEIGHT, &PIXELS)?.with_largest_index(1);
        let low = create_from_view(&mut renderer, place, view)?;
        let colors = palette(2)?;
        let texels = drawn(&mut renderer, low, colors.clone(), MaskPolicy::Opaque)?;
        for (texel, index) in texels.iter().zip(PIXELS) {
            if index > 1 {
                assert_eq!(*texel, [0, 0, 0, 0], "{place:?}");
            } else {
                assert_ne!(texel[3], 0, "{place:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_view_makes_the_same_image_as_owned_data() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    // 300 texels and a gutter on each side do not fit a 256-texel page.
    let small = AtlasConfig {
        page_size: AtlasConfig::SMALLEST_PAGE_SIZE,
    };
    let wide: Vec<u8> = (0..300 * 3).map(|pixel| (pixel % 4) as u8).collect();
    let cases: [(u32, u32, &[u8]); 2] = [(WIDTH, HEIGHT, &PIXELS), (300, 3, &wide)];
    for (width, height, pixels) in cases {
        let (owned_atlas, viewed_atlas) = (
            renderer.create_atlas_with(small)?,
            renderer.create_atlas_with(small)?,
        );
        let owned = [
            renderer.create_indexed_image(IndexedImageData::new(
                width,
                height,
                pixels.to_vec(),
            )?)?,
            renderer.create_indexed_image_in(
                owned_atlas,
                IndexedImageData::new(width, height, pixels.to_vec())?,
            )?,
        ];
        let view = IndexedImageView::new(width, height, pixels)?;
        let viewed = [
            renderer.create_indexed_image_from_view(view)?,
            renderer.create_indexed_image_in_from_view(viewed_atlas, view)?,
        ];
        for (owned, viewed) in owned.into_iter().zip(viewed) {
            assert_eq!(
                drawn(&mut renderer, viewed, palette(4)?, MaskPolicy::Opaque)?,
                drawn(&mut renderer, owned, palette(4)?, MaskPolicy::Opaque)?,
            );
            assert_eq!(
                renderer.indexed_image_atlas_page(viewed).is_some(),
                renderer.indexed_image_atlas_page(owned).is_some(),
            );
        }
        let memory = renderer.atlas_memory(viewed_atlas)?;
        assert_eq!(memory, renderer.atlas_memory(owned_atlas)?);
        // The wide image has a texture of its own that belongs to the atlas.
        let standalone = if width > AtlasConfig::SMALLEST_PAGE_SIZE {
            u64::from(width * height)
        } else {
            0
        };
        assert_eq!(memory.standalone_bytes, standalone);
    }
    Ok(())
}

#[test]
fn the_buffer_lent_for_one_image_is_free_for_the_next() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    for place in [Place::Own, Place::Atlas(atlas)] {
        let mut buffer = vec![0u8; PIXELS.len()];
        let mut images = Vec::new();
        for value in 1..=3u8 {
            buffer.fill(value);
            let view = IndexedImageView::new(WIDTH, HEIGHT, &buffer)?.with_largest_index(value);
            images.push(create_from_view(&mut renderer, place, view)?);
        }
        buffer.fill(0);
        let colors = palette(4)?;
        for (image, value) in images.into_iter().zip(1..=3u8) {
            let texels = drawn(&mut renderer, image, colors.clone(), MaskPolicy::Opaque)?;
            let expected = drawn_color(&colors, value);
            assert!(texels.iter().all(|texel| *texel == expected), "{place:?}");
        }
    }
    Ok(())
}

/// The RGBA8 texel `index` of `palette` draws as, unmasked.
fn drawn_color(palette: &Palette, index: u8) -> [u8; 4] {
    let color = palette.colors()[index as usize];
    [color.r, color.g, color.b, color.a].map(|channel| (channel * 255.0).round() as u8)
}

#[test]
fn an_atlas_that_refuses_a_view_hands_it_back_with_nothing_changed() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas_with(AtlasConfig {
        page_size: AtlasConfig::SMALLEST_PAGE_SIZE,
    })?;
    let wide = vec![1u8; 300 * 3];
    let cases: [(u32, u32, &[u8]); 2] = [(WIDTH, HEIGHT, &PIXELS), (300, 3, &wide)];
    for (width, height, pixels) in cases {
        let before = renderer.atlas_memory(atlas)?;
        let view = IndexedImageView::new(width, height, pixels)?;
        // A new page, or a texture of its own, is more than nothing.
        let AtlasAdmission::Full(back) =
            renderer.try_create_indexed_image_in_from_view(atlas, view, 0)?
        else {
            panic!("an atlas with no room took the image");
        };
        assert_eq!(back, view);
        assert!(std::ptr::eq(back.indices(), pixels));
        assert_eq!(renderer.atlas_memory(atlas)?, before);
        let data = IndexedImageData::new(width, height, pixels.to_vec())?;
        assert!(matches!(
            renderer.try_create_indexed_image_in(atlas, data, 0)?,
            AtlasAdmission::Full(_)
        ));

        let AtlasAdmission::Created(viewed) =
            renderer.try_create_indexed_image_in_from_view(atlas, view, u64::MAX)?
        else {
            panic!("an atlas with room refused the image");
        };
        let owned = renderer.create_indexed_image(IndexedImageData::new(
            width,
            height,
            pixels.to_vec(),
        )?)?;
        assert_eq!(
            drawn(&mut renderer, viewed, palette(4)?, MaskPolicy::Opaque)?,
            drawn(&mut renderer, owned, palette(4)?, MaskPolicy::Opaque)?,
        );
    }
    Ok(())
}

#[test]
fn a_view_checks_its_buffer_as_owned_data_does() {
    for (width, height, len) in [(0, 2, 0), (2, 0, 0), (2, 2, 3), (2, 2, 5)] {
        let pixels = vec![0; len];
        assert_eq!(
            IndexedImageView::new(width, height, &pixels)
                .unwrap_err()
                .to_string(),
            IndexedImageData::new(width, height, pixels.clone())
                .unwrap_err()
                .to_string(),
        );
    }
}
