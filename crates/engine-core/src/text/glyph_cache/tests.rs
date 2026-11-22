//! TTF cache release regressions for explicit font unload.
//!
//! These tests inspect private cache storage and exercise renderer unload through
//! extracted glyph snapshots. They keep cache lifetime, surviving-font rebuilds,
//! page identity, and churn limits covered without exposing diagnostics publicly.

use std::sync::Arc;

use crate::{
    test_renderer, uvec2, BitmapFontData, BitmapFontMetrics, BitmapFontPageData, BitmapFontPageId,
    BitmapGlyph, BitmapGlyphRect, ItemId, LayerConfig, RenderQuad, RenderTexture, RendererConfig,
    TextInit, TtfFontData,
};

use super::*;
use crate::renderer::gpu_uses::GpuUses;

fn kenney_ttf() -> TtfFontData {
    crate::tests::kenney_ttf()
}

fn bitmap_font() -> BitmapFontData {
    let page =
        BitmapFontPageData::rgba(BitmapFontPageId::new(0), uvec2(2, 2), vec![255; 2 * 2 * 4])
            .expect("test bitmap page should be valid");
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(2))
        .default_advance_px(1.0)
        .space_advance_px(1.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(
                    BitmapGlyphRect::xywh(0, 0, 1, 1)
                        .expect("test bitmap glyph rect should be valid"),
                )
                .advance_px(1.0),
        )
        .build()
        .expect("test bitmap font should be valid")
}

fn glyph_line(text: &str) -> [GlyphLine; 1] {
    [GlyphLine {
        text: text.to_owned(),
        width: 0.0,
    }]
}

fn glyph_page_for_item(quads: &[RenderQuad], item: ItemId) -> GlyphAtlasTexture {
    let quad = quads
        .iter()
        .find(|quad| quad.item == item)
        .expect("text item should emit a glyph quad");
    let RenderTexture::GlyphAtlas { page, .. } = &quad.texture else {
        panic!("TTF text should use a glyph atlas page");
    };
    page.clone()
}

fn one_glyph_per_page_fixture(font: &TtfFontData) -> (char, u32) {
    for ch in "WMQ@#".chars() {
        for font_size in (1..=1_024).rev() {
            let metrics = font.metrics(ch, font_size as f32);
            let width = metrics.width as u32;
            let height = metrics.height as u32;
            if glyph_fits_atlas(width, height)
                && width + GLYPH_PADDING * 2 > GLYPH_ATLAS_SIZE / 2
                && height + GLYPH_PADDING * 2 > GLYPH_ATLAS_SIZE / 2
            {
                return (ch, font_size);
            }
        }
    }
    panic!("test font should provide a glyph large enough to occupy one atlas page");
}

#[test]
fn unload_font_cache_invalidation_releases_entries_pages_and_snapshots() {
    let font = kenney_ttf();
    let mut cache = TtfGlyphCache::new();
    cache.begin_frame(QuantizedOutputScale::ONE, GLYPH_ATLAS_SIZE);
    cache.prepare_text(&font, 1, 24, &glyph_line("A"));
    cache.finish_frame();

    let next_scale = QuantizedOutputScale::from_actual(2.0);
    cache.begin_frame(next_scale, GLYPH_ATLAS_SIZE);
    cache.prepare_text(&font, 2, 24, &glyph_line("B"));
    cache.finish_frame();

    let extracted_page = cache
        .page_texture(next_scale, 0)
        .expect("prepared glyph should have an atlas page");
    let extracted_pixels = Arc::downgrade(&extracted_page.pixels);
    assert!(!cache.entries.is_empty());
    assert!(!cache.pages.is_empty());
    assert_eq!(cache.previous_scale, Some(QuantizedOutputScale::ONE));
    assert!(!cache.budget.dirty_pages.is_empty());
    assert_eq!(Arc::strong_count(&extracted_page.pixels), 2);
    let remaining_rasters = cache.budget.remaining_rasters;
    let remaining_dirty_pages = cache.budget.remaining_dirty_pages;
    assert!(remaining_rasters < MAX_GLYPH_RASTERS_PER_FRAME);
    assert!(remaining_dirty_pages < MAX_DIRTY_PAGES_PER_FRAME);

    cache.invalidate_font(2);

    assert!(cache.entries.is_empty());
    assert_eq!(cache.entries.capacity(), 0);
    assert!(cache.pages.is_empty());
    assert_eq!(cache.pages.capacity(), 0);
    assert_eq!(cache.previous_scale, None);
    assert_eq!(cache.budget.remaining_rasters, remaining_rasters);
    assert_eq!(cache.budget.remaining_dirty_pages, remaining_dirty_pages);
    assert!(cache.budget.dirty_pages.is_empty());
    assert_eq!(cache.budget.dirty_pages.capacity(), 0);
    assert_eq!(Arc::strong_count(&extracted_page.pixels), 1);
    assert!(extracted_pixels.upgrade().is_some());

    drop(extracted_page);
    assert!(extracted_pixels.upgrade().is_none());
}

#[test]
fn unload_font_uncached_and_bitmap_fonts_preserve_existing_ttf_page() -> crate::Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let cached_font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let cached_item = renderer.create_text(TextInit::new(cached_font, layer).text("A"))?;

    let initial_quads = renderer.render_quads();
    let initial_page = glyph_page_for_item(&initial_quads, cached_item);
    drop(initial_quads);

    let uncached_ttf = renderer.create_ttf_font(kenney_ttf())?;
    renderer.unload_font(uncached_ttf)?;
    let after_ttf_quads = renderer.render_quads();
    let after_ttf_page = glyph_page_for_item(&after_ttf_quads, cached_item);
    assert_eq!(after_ttf_page.id, initial_page.id);
    assert!(Arc::ptr_eq(&after_ttf_page.pixels, &initial_page.pixels));
    drop(after_ttf_quads);

    let uncached_bitmap = renderer.create_bitmap_font(bitmap_font())?;
    renderer.unload_font(uncached_bitmap)?;
    let after_bitmap_quads = renderer.render_quads();
    let after_bitmap_page = glyph_page_for_item(&after_bitmap_quads, cached_item);
    assert_eq!(after_bitmap_page.id, initial_page.id);
    assert!(Arc::ptr_eq(&after_bitmap_page.pixels, &initial_page.pixels));
    Ok(())
}

#[test]
fn unload_font_rerasterizes_surviving_font_on_a_newer_page() -> crate::Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let removed_font = renderer.create_ttf_font(kenney_ttf())?;
    let surviving_font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(removed_font, layer).text("A"))?;
    let surviving_item = renderer.create_text(TextInit::new(surviving_font, layer).text("B"))?;

    let old_quads = renderer.render_quads();
    let old_page = glyph_page_for_item(&old_quads, surviving_item);
    drop(old_quads);
    assert_eq!(Arc::strong_count(&old_page.pixels), 2);

    renderer.unload_font(removed_font)?;
    assert_eq!(Arc::strong_count(&old_page.pixels), 1);

    let rebuilt_quads = renderer.render_quads();
    assert_eq!(rebuilt_quads.len(), 1);
    let rebuilt_page = glyph_page_for_item(&rebuilt_quads, surviving_item);
    assert!(rebuilt_page.id > old_page.id);
    assert!(!Arc::ptr_eq(&rebuilt_page.pixels, &old_page.pixels));
    drop(rebuilt_quads);
    assert_eq!(Arc::strong_count(&rebuilt_page.pixels), 2);

    renderer.unload_font(removed_font)?;
    assert_eq!(Arc::strong_count(&rebuilt_page.pixels), 2);
    let cached_quads = renderer.render_quads();
    let cached_page = glyph_page_for_item(&cached_quads, surviving_item);
    assert_eq!(cached_page.id, rebuilt_page.id);
    assert!(Arc::ptr_eq(&cached_page.pixels, &rebuilt_page.pixels));
    Ok(())
}

#[test]
fn unload_font_churn_does_not_exhaust_scale_page_limit() -> crate::Result<()> {
    let font_data = kenney_ttf();
    let (ch, font_size) = one_glyph_per_page_fixture(&font_data);
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mut previous_page_id = None;

    for _ in 0..=MAX_PAGES_PER_SCALE {
        let font = renderer.create_ttf_font(font_data.clone())?;
        let item = renderer.create_text(
            TextInit::new(font, layer)
                .text(ch.to_string())
                .font_size_px(font_size),
        )?;

        let quads = renderer.render_quads();
        let page = glyph_page_for_item(&quads, item);
        if let Some(previous_page_id) = previous_page_id {
            assert!(page.id > previous_page_id);
        }
        previous_page_id = Some(page.id);

        renderer.unload_font(font)?;
    }
    Ok(())
}

#[test]
fn new_glyphs_are_logged_and_written_into_the_unshared_page() {
    let mut page = GlyphAtlasPage::new(1, 64, 64);
    let first = page.allocate(2, 3).unwrap();
    page.write_alpha_rect(first, &[9; 6]);
    assert!(page.finish_snapshot());
    let published = page.texture();
    let pixels = Arc::as_ptr(&published.pixels);
    drop(published);

    let second = page.allocate(4, 1).unwrap();
    page.write_alpha_rect(second, &[7; 4]);
    assert!(page.finish_snapshot());
    let texture = page.texture();
    assert_eq!(Arc::as_ptr(&texture.pixels), pixels, "no page copy");
    let regions: Vec<_> = texture.changes.since(1).unwrap().collect();
    assert_eq!(regions, [second]);
    assert_eq!(texture.changes.since(0).unwrap().count(), 2);
}

#[test]
fn a_held_glyph_page_snapshot_keeps_its_pixels() {
    let mut page = GlyphAtlasPage::new(1, 64, 64);
    let held = page.texture();
    let rect = page.allocate(1, 1).unwrap();
    page.write_alpha_rect(rect, &[200]);
    page.finish_snapshot();
    let at = ((rect.y * 64 + rect.x) * 4 + 3) as usize;
    assert_eq!(held.pixels[at], 0);
    assert_eq!(page.texture().pixels[at], 200);
}

#[test]
fn empty_page_placement_agrees_with_boundary_preflight() {
    let page = GlyphAtlasPage::new(1, GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);
    for width in 500..=513 {
        for height in 500..=513 {
            assert_eq!(
                glyph_fits_atlas(width, height),
                page.next_allocation(width, height).is_some(),
                "glyph {width}x{height}",
            );
        }
    }
    let mut cache = TtfGlyphCache::new();
    for height in [507, 508, u32::MAX] {
        assert!(cache
            .reserve_glyph_rect(QuantizedOutputScale::ONE, 10, height)
            .is_none());
        assert_eq!(cache.total_page_count(), 0);
    }
}

#[test]
fn rejected_text_mutation_preserves_text_font_and_layout() -> crate::Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let replacement = renderer.create_bitmap_font(bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_text(TextInit::new(font, layer).text("A"))?;
    let before = renderer.render_quads();

    assert!(renderer
        .update_text(
            item,
            crate::TextMutation::new()
                .text("B")
                .font(replacement)
                .font_size_px(0)
        )
        .is_err());

    renderer.unload_font(replacement)?;
    let after = renderer.render_quads();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0].positions, before[0].positions);
    assert_eq!(after[0].source_rect, before[0].source_rect);
    assert_eq!(
        glyph_page_for_item(&after, item).id,
        glyph_page_for_item(&before, item).id
    );
    Ok(())
}

/// Mark every page the cache has as drawn by a submission nothing says has
/// finished.
fn mark_all_busy(cache: &mut TtfGlyphCache, uses: &mut GpuUses, serial: u64) {
    let ids: Vec<u64> = cache.pages.values().flatten().map(|page| page.id).collect();
    uses.record_submission(&crate::renderer::GpuSubmission {
        context: 1,
        serial,
        textures: &ids,
    });
    cache.mark_busy_pages(uses);
}

#[test]
fn glyphs_go_on_a_new_page_rather_than_a_busy_one_within_a_bound() {
    let mut cache = TtfGlyphCache::new();
    let mut uses = GpuUses::default();
    let scale = QuantizedOutputScale::ONE;
    let (first, _) = cache.reserve_glyph_rect(scale, 10, 10).unwrap();
    for serial in 1..MOST_BUSY_PAGES_WITH_ROOM as u64 {
        mark_all_busy(&mut cache, &mut uses, serial);
        cache.budget = GlyphBuildBudget::default();
        let (page, _) = cache.reserve_glyph_rect(scale, 10, 10).unwrap();
        assert_eq!(page, serial as usize, "a new page beside the busy ones");
    }
    mark_all_busy(&mut cache, &mut uses, 100);
    cache.budget = GlyphBuildBudget::default();
    let pages = cache.total_page_count();
    let (page, _) = cache.reserve_glyph_rect(scale, 10, 10).unwrap();
    assert_eq!(
        cache.total_page_count(),
        pages,
        "enough busy pages have room"
    );
    assert_eq!(page, first);
    assert_eq!(cache.busy_page_writes(), 1);
}

#[test]
fn every_glyph_placed_counts_as_a_placement() {
    let mut cache = TtfGlyphCache::new();
    let scale = QuantizedOutputScale::ONE;
    assert_eq!(cache.placements(), 0);
    cache.reserve_glyph_rect(scale, 10, 10).unwrap();
    cache.reserve_glyph_rect(scale, 10, 10).unwrap();
    assert_eq!(cache.placements(), 2);
}
