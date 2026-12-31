//! Opaque grey images held at one byte per texel
//! (`RendererBackendCaps::grey_textures`).

use std::sync::atomic::{AtomicU8, Ordering};

use super::*;

/// The side of a picture just large enough to be held so.
const SIDE: u32 = 128;
const TEXELS: usize = (SIDE * SIDE) as usize;

fn renderer(grey_textures: bool, max_texture_size: u32) -> Result<Renderer> {
    test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            uploads_textures: true,
            grey_textures,
            max_texture_size: UVec2::splat(max_texture_size),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })
}

/// The level of each texel of a grey picture that differs from its neighbours.
fn levels(texels: usize) -> Vec<u8> {
    (0..texels).map(|texel| (texel * 7 % 251) as u8).collect()
}

fn rgba(levels: &[u8]) -> Vec<u8> {
    levels
        .iter()
        .flat_map(|&level| [level, level, level, 255])
        .collect()
}

fn snapshot(renderer: &Renderer, image: Image) -> ImageSnapshot {
    renderer.image_ready_texture(image).expect("ready").0
}

/// The texture of a new image of `pixels`, `SIDE` wide.
fn texture(renderer: &mut Renderer, pixels: Vec<u8>) -> Result<ImageSnapshot> {
    let height = pixels.len() as u32 / 4 / SIDE;
    let image = renderer.create_image(ImageData::rgba8(SIDE, height, pixels)?)?;
    Ok(snapshot(renderer, image))
}

#[test]
fn an_opaque_grey_image_is_one_byte_per_texel_to_the_host_and_rgba8_to_others() -> Result<()> {
    let mut renderer = renderer(true, 1024)?;
    let levels = levels(TEXELS);
    let pixels = texture(&mut renderer, rgba(&levels))?.pixels;
    assert!(pixels.is_grey());
    assert_eq!(pixels.len(), TEXELS);
    for _ in 0..2 {
        let upload = pixels.read_for_upload();
        assert!(upload.is_grey());
        assert_eq!(*upload, levels[..]);
        let read = pixels.read();
        assert!(!read.is_grey());
        assert_eq!(*read, rgba(&levels)[..]);
    }
    assert_eq!(pixels.in_memory(), None, "not as RGBA8");
    assert_eq!(
        pixels.kept_in_memory().in_memory(),
        Some(&rgba(&levels)[..])
    );
    Ok(())
}

#[test]
fn an_image_that_is_not_all_opaque_grey_or_is_small_stays_rgba8() -> Result<()> {
    let mut renderer = renderer(true, 1024)?;
    let grey = rgba(&levels(TEXELS));
    let mut coloured = grey.clone();
    coloured[TEXELS * 4 - 2] ^= 1;
    let mut translucent = grey.clone();
    translucent[TEXELS * 4 - 1] = 254;
    let small = grey[..grey.len() - SIDE as usize * 4].to_vec();
    for pixels in [coloured, translucent, small] {
        let texture = texture(&mut renderer, pixels.clone())?.pixels;
        assert!(!texture.is_grey());
        assert_eq!(texture.len(), pixels.len());
        assert_eq!(texture.in_memory(), Some(&pixels[..]));
        assert_eq!(*texture.read_for_upload(), pixels[..]);
    }
    Ok(())
}

#[test]
fn a_host_without_the_capability_gets_rgba8() -> Result<()> {
    let mut renderer = renderer(false, 1024)?;
    let grey = rgba(&levels(TEXELS));
    let pixels = texture(&mut renderer, grey.clone())?.pixels;
    assert!(!pixels.is_grey());
    assert_eq!(pixels.in_memory(), Some(&grey[..]));
    assert_eq!(*pixels.read_for_upload(), grey[..]);
    Ok(())
}

#[test]
fn a_grey_image_on_an_atlas_page_stays_rgba8_and_one_too_large_for_it_counts_one_byte() -> Result<()>
{
    let mut renderer = renderer(true, 1024)?;
    let atlas = renderer.create_atlas_with(AtlasConfig { page_size: 256 })?;
    let packed = ImageData::rgba8(SIDE, SIDE, rgba(&levels(TEXELS)))?;
    let packed = renderer.create_image_in(atlas, packed)?;
    let page = snapshot(&renderer, packed).pixels;
    assert!(!page.is_grey());
    assert!(page.in_memory().is_some());

    let bytes = 512 * 64;
    let large = ImageData::rgba8(512, 64, rgba(&levels(bytes)))?;
    let limit = renderer.atlas_memory(atlas)?.total_bytes() + bytes as u64;
    let AtlasAdmission::Full(large) = renderer.try_create_image_in(atlas, large, limit - 1)? else {
        panic!("one byte too many");
    };
    assert_eq!(large.pixels().len(), 4 * bytes, "given back as it came");
    let AtlasAdmission::Created(large) = renderer.try_create_image_in(atlas, large, limit)? else {
        panic!("it fits");
    };
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, bytes as u64);
    renderer.unload_image(large)?;
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, 0);
    Ok(())
}

#[test]
fn a_grey_image_made_again_is_one_byte_per_texel_each_time() -> Result<()> {
    /// What the image's `make` gives.
    const SAME: u8 = 0;
    const COLOURED: u8 = 1;
    const NONE: u8 = 2;

    let mut renderer = renderer(true, 1024)?;
    let levels = levels(TEXELS);
    let grey = rgba(&levels);
    let mut coloured = grey.clone();
    coloured[0] ^= 1;
    let gives = Arc::new(AtomicU8::new(NONE));
    let make = {
        let (gives, grey, coloured) = (gives.clone(), grey.clone(), coloured.clone());
        move || match gives.load(Ordering::Relaxed) {
            SAME => Some(grey.clone()),
            COLOURED => Some(coloured.clone()),
            _ => None,
        }
    };
    let data = ImageData::rgba8(SIDE, SIDE, grey.clone())?.made_again_by(make);
    let image = renderer.create_image(data)?;
    let pixels = snapshot(&renderer, image).pixels;
    assert_eq!(pixels.len(), TEXELS);
    let first = pixels.read_for_upload();
    assert!(first.is_grey());
    assert_eq!(*first, levels[..], "the first upload makes nothing");

    gives.store(SAME, Ordering::Relaxed);
    for _ in 0..2 {
        let again = pixels.read_for_upload();
        assert!(again.is_grey());
        assert_eq!(*again, levels[..]);
        assert_eq!(*pixels.read(), grey[..]);
    }
    // A picture that isn't grey any more shows as it is now.
    for (what, texels) in [(COLOURED, coloured), (NONE, vec![0; TEXELS * 4])] {
        gives.store(what, Ordering::Relaxed);
        let again = pixels.read_for_upload();
        assert!(!again.is_grey());
        assert_eq!(*again, texels[..]);
        assert_eq!(*pixels.read(), texels[..]);
    }
    Ok(())
}

/// The one texture `renderer`'s scene draws from.
fn drawn(renderer: &mut Renderer) -> ImageSnapshot {
    let mut primitives = Vec::new();
    renderer.render_primitives_into(&mut primitives);
    let texture = match &primitives[0] {
        RenderPrimitive::Quad(quad) => &quad.texture,
        RenderPrimitive::Mesh(mesh) => &mesh.texture,
    };
    let RenderTexture::Image { snapshot, .. } = texture else {
        panic!("an image's texture: {texture:?}");
    };
    snapshot.clone()
}

#[test]
fn copies_cut_from_a_grey_image_are_rgba8() -> Result<()> {
    let grey = rgba(&levels(TEXELS));
    let data = ImageData::rgba8(SIDE, SIDE, grey.clone())?.with_filter(TextureFilter::Linear);

    // The bordered copy a repeating mesh samples.
    let mut repeating = renderer(true, 1024)?;
    let image = repeating.create_image(data.clone())?;
    let layer = repeating.create_layer(LayerConfig::default())?;
    repeating.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .wrap(MeshWrap::REPEAT),
    )?;
    let copy = drawn(&mut repeating);
    assert_eq!((copy.width, copy.height), (SIDE + 2, SIDE + 2));
    let texels = copy.pixels.in_memory().expect("RGBA8, in memory");
    let second_row = (SIDE as usize + 2 + 1) * 4;
    assert_eq!(
        texels[second_row..second_row + SIDE as usize * 4],
        grey[..SIDE as usize * 4]
    );

    // An image larger than the largest texture draws from RGBA8 tiles only.
    let mut tiled = renderer(true, 64)?;
    let image = tiled.create_image(data)?;
    assert!(!snapshot(&tiled, image).pixels.is_grey());
    let layer = tiled.create_layer(LayerConfig::default())?;
    tiled.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let tile = drawn(&mut tiled);
    let texels = tile.pixels.in_memory().expect("RGBA8, in memory");
    let row = tile.width as usize * 4;
    assert_eq!(texels[..row], grey[..row]);
    Ok(())
}
