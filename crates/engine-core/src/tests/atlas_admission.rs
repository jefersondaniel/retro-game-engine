//! Adding images to an atlas only within a number of bytes, and the pages each
//! lies on (ADR 0070).

use super::*;

/// Pages of 64 texels a side, so a page is small and its bytes easy to count.
const SIDE: u32 = 64;
/// An indexed page of that side, whole: 64 rows is where a page starts.
const INDEX_PAGE: u64 = (SIDE * SIDE) as u64;

fn small_pages() -> Result<Renderer> {
    test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(SIDE, SIDE),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })
}

fn indexed(width: u32, height: u32, index: u8) -> Result<IndexedImageData> {
    IndexedImageData::new(width, height, vec![index; (width * height) as usize])
}

fn rgba(width: u32, height: u32) -> Result<ImageData> {
    ImageData::rgba8(width, height, [255; 4].repeat((width * height) as usize))
}

fn created<T, D>(admission: AtlasAdmission<T, D>) -> T {
    match admission {
        AtlasAdmission::Created(made) => made,
        AtlasAdmission::Full(_) => panic!("expected the image to go in"),
    }
}

fn full<T, D>(admission: AtlasAdmission<T, D>) -> D {
    match admission {
        AtlasAdmission::Full(data) => data,
        AtlasAdmission::Created(_) => panic!("expected the atlas to be full"),
    }
}

#[test]
fn an_image_goes_in_up_to_the_limit_and_past_it_comes_back_with_nothing_changed() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    renderer.create_indexed_image_in(atlas, indexed(8, 8, 1)?)?;
    let before = renderer.atlas_memory(atlas)?;
    assert_eq!(before.total_bytes(), INDEX_PAGE);

    // Beside the first, on the page as it is: it adds nothing.
    created(renderer.try_create_indexed_image_in(atlas, indexed(8, 8, 2)?, INDEX_PAGE)?);
    // As tall as a page, it needs a page of its own.
    let tall = indexed(60, 62, 3)?;
    let back =
        full(renderer.try_create_indexed_image_in(atlas, tall.clone(), 2 * INDEX_PAGE - 1)?);
    assert_eq!(back, tall, "the data comes back as it was");
    assert_eq!(renderer.atlas_memory(atlas)?.page_bytes, before.page_bytes);
    let mut pages = Vec::new();
    renderer.atlas_pages(atlas, &mut pages)?;
    assert_eq!(pages.len(), 1, "no page opened");
    assert_eq!(pages[0].images, 2);

    let image = created(renderer.try_create_indexed_image_in(atlas, back, 2 * INDEX_PAGE)?);
    assert_eq!(renderer.atlas_memory(atlas)?.total_bytes(), 2 * INDEX_PAGE);
    assert!(renderer.indexed_image_atlas_page(image).is_some());
    Ok(())
}

#[test]
fn full_color_and_indexed_pages_count_against_one_limit() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    renderer.create_image_in(atlas, rgba(8, 8)?)?;
    let color_page = renderer.atlas_memory(atlas)?.total_bytes();
    assert_eq!(color_page, 4 * INDEX_PAGE);
    // An indexed image opens an index page, which the colour page leaves no
    // room for under a limit of the colour page alone.
    full(renderer.try_create_indexed_image_in(atlas, indexed(8, 8, 1)?, color_page)?);
    created(renderer.try_create_indexed_image_in(
        atlas,
        indexed(8, 8, 1)?,
        color_page + INDEX_PAGE,
    )?);
    // And a colour image that needs a page now finds no room either.
    full(renderer.try_create_image_in(atlas, rgba(60, 62)?, color_page + INDEX_PAGE)?);
    Ok(())
}

#[test]
fn an_image_too_large_for_a_page_counts_its_own_bytes() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    let large = indexed(SIDE + 10, 8, 1)?;
    let bytes = u64::from(SIDE + 10) * 8;
    let large = full(renderer.try_create_indexed_image_in(atlas, large, bytes - 1)?);
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, 0);
    let image = created(renderer.try_create_indexed_image_in(atlas, large, bytes)?);
    assert_eq!(renderer.atlas_memory(atlas)?.standalone_bytes, bytes);
    assert_eq!(
        renderer.indexed_image_atlas_page(image),
        None,
        "a texture of its own, on no page"
    );
    let colour = rgba(SIDE + 10, 8)?;
    full(renderer.try_create_image_in(atlas, colour, bytes + 4 * bytes - 1)?);
    Ok(())
}

#[test]
fn an_atlas_already_over_its_limit_takes_only_what_adds_nothing() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    renderer.create_indexed_image_in(atlas, indexed(8, 8, 1)?)?;
    renderer.create_indexed_image_in(atlas, indexed(60, 62, 1)?)?;
    let over = INDEX_PAGE;
    assert!(renderer.atlas_memory(atlas)?.total_bytes() > over);
    created(renderer.try_create_indexed_image_in(atlas, indexed(8, 8, 2)?, over)?);
    full(renderer.try_create_indexed_image_in(atlas, indexed(60, 62, 2)?, over)?);
    Ok(())
}

#[test]
fn each_image_names_its_page_until_the_page_goes_and_a_new_page_has_a_new_name() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    let first = renderer.create_indexed_image_in(atlas, indexed(8, 8, 1)?)?;
    let beside = renderer.create_indexed_image_in(atlas, indexed(8, 8, 1)?)?;
    let tall = renderer.create_indexed_image_in(atlas, indexed(60, 62, 1)?)?;
    let colour = renderer.create_image_in(atlas, rgba(4, 4)?)?;
    let page = renderer.indexed_image_atlas_page(first).unwrap();
    assert_eq!(renderer.indexed_image_atlas_page(beside), Some(page));
    let other = renderer.indexed_image_atlas_page(tall).unwrap();
    assert_ne!(other, page);
    let colour_page = renderer.image_atlas_page(colour).unwrap();
    let mut pages = Vec::new();
    renderer.atlas_pages(atlas, &mut pages)?;
    assert_eq!(pages.len(), 3);
    assert_eq!(pages[0].page, colour_page, "full-color pages first");
    let memory = renderer.atlas_memory(atlas)?;
    assert_eq!(
        pages.iter().map(|page| page.page_bytes).sum::<u64>(),
        memory.page_bytes
    );
    assert_eq!(
        pages.iter().map(|page| page.cell_bytes).sum::<u64>(),
        memory.cell_bytes
    );

    renderer.unload_indexed_image(tall)?;
    assert_eq!(renderer.indexed_image_atlas_page(tall), None, "unloaded");
    renderer.atlas_pages(atlas, &mut pages)?;
    assert!(
        pages.iter().all(|listed| listed.page != other),
        "its page went with it"
    );
    let again = renderer.create_indexed_image_in(atlas, indexed(60, 62, 1)?)?;
    assert_ne!(
        renderer.indexed_image_atlas_page(again),
        Some(other),
        "a new page, a new name"
    );
    let loose = renderer.create_image(rgba(4, 4)?)?;
    assert_eq!(renderer.image_atlas_page(loose), None, "not in an atlas");
    Ok(())
}

#[test]
fn palette_memory_counts_shared_rows_once() -> Result<()> {
    let mut renderer = small_pages()?;
    let atlas = renderer.create_atlas()?;
    let image = renderer.create_indexed_image_in(atlas, indexed(4, 4, 1)?)?;
    let other = renderer.create_indexed_image_in(atlas, indexed(4, 4, 1)?)?;
    assert_eq!(renderer.palette_memory().rows_in_use, 0);
    let white = Palette::from_colors(vec![Color::WHITE; 4])?;
    let first = renderer.palette_variant(image, white.clone(), MaskPolicy::Opaque)?;
    renderer.palette_variant(other, white, MaskPolicy::Opaque)?;
    let memory = renderer.palette_memory();
    assert_eq!(memory.rows_in_use, 1, "one palette and mask, one row");
    assert!(memory.page_bytes > 0);
    renderer.destroy_palette_variant(first)?;
    assert_eq!(
        renderer.palette_memory().rows_in_use,
        1,
        "the other still uses it"
    );
    Ok(())
}

#[test]
fn an_atlas_may_ask_for_smaller_pages() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let small = renderer.create_atlas_with(AtlasConfig { page_size: 256 })?;
    let default = renderer.create_atlas()?;
    // 300 texels wide: a page of its own at 256, on a page at 2048.
    for atlas in [small, default] {
        renderer.create_indexed_image_in(atlas, indexed(300, 8, 1)?)?;
        renderer.create_indexed_image_in(atlas, indexed(8, 8, 1)?)?;
    }
    let small_memory = renderer.atlas_memory(small)?;
    assert_eq!(small_memory.standalone_bytes, 300 * 8);
    assert_eq!(
        small_memory.page_bytes,
        256 * 64,
        "one short 256-texel page"
    );
    assert_eq!(renderer.atlas_memory(default)?.standalone_bytes, 0);
    for page_size in [0, 100, 128, 4096] {
        assert!(renderer
            .create_atlas_with(AtlasConfig { page_size })
            .is_err());
    }
    Ok(())
}
