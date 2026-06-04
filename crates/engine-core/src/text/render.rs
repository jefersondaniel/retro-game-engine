//! Text render-quad extraction and glyph cache plumbing.
//!
//! This module converts retained `TextItem` state into backend-neutral
//! `RenderQuad`s. It owns text-specific glyph placement, cache lookup, and
//! atlas allocation so `renderer.rs` can stay focused on public item lifecycle
//! and cross-item draw ordering.

use std::collections::HashMap;

use glam::{vec2, Vec2};

use crate::renderer::{
    AtlasRegionRect, BitmapFontPageTexture, ItemId, RenderPrimitive, RenderPrimitiveState,
    RenderQuad, RenderTexture,
};
use crate::text::{
    CachedGlyph, GlyphAtlasPage, GlyphKey, TextAlign, TextItem, TextSnap, GLYPH_ATLAS_SIZE,
};
use crate::{BitmapGlyphRect, FontPayload, Transform2D, TtfFontData};

pub(crate) fn render_text_primitives(
    item: ItemId,
    text: &TextItem,
    glyph_cache: &mut HashMap<GlyphKey, CachedGlyph>,
    glyph_pages: &mut Vec<GlyphAtlasPage>,
    next_glyph_page_id: &mut u64,
    transform: Transform2D,
    state: RenderPrimitiveState,
    primitives: &mut Vec<RenderPrimitive>,
) {
    text.font.with_ready_payload(|payload| {
        let (ascent, line_height) = match payload {
            FontPayload::Ttf(font_data) => {
                let line_metrics = font_data
                    .font()
                    .horizontal_line_metrics(text.font_size as f32);
                line_metrics
                    .map(|metrics| (metrics.ascent, metrics.new_line_size))
                    .unwrap_or((text.font_size as f32, text.font_size as f32))
            }
            FontPayload::Bitmap(font_data) => {
                let scale = text.font_size as f32 / font_data.native_glyph_height_px() as f32;
                (0.0, font_data.line_height_px() * scale)
            }
        };

        text.with_layout_lines(payload, |lines| {
            for (line_index, line) in lines.iter().enumerate() {
                let x_offset = match text.options.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => -line.width * 0.5,
                    TextAlign::Right => -line.width,
                };
                let mut pen_x = text.position.x + x_offset;
                let baseline_y = text.position.y + line_index as f32 * line_height + ascent;
                let mut last = None;
                for ch in line.text.chars() {
                    let kerning = match &payload {
                        FontPayload::Ttf(font_data) => last
                            .and_then(|left| {
                                font_data
                                    .font()
                                    .horizontal_kern(left, ch, text.font_size as f32)
                            })
                            .unwrap_or(0.0),
                        FontPayload::Bitmap(_) => 0.0,
                    };
                    pen_x += kerning;
                    match payload {
                        FontPayload::Ttf(font_data) => {
                            let glyph = cached_glyph(
                                glyph_cache,
                                glyph_pages,
                                next_glyph_page_id,
                                font_data,
                                text.font.debug_id(),
                                text.font_size,
                                ch,
                            );
                            if let Some(rect) = glyph.rect {
                                let page = glyph_pages[glyph.page_index].texture();
                                let position = snap_position(
                                    text.options.snap,
                                    vec2(
                                        pen_x + glyph.xmin as f32,
                                        baseline_y - glyph.ymin as f32 - glyph.height as f32,
                                    ),
                                );
                                let size = vec2(glyph.width as f32, glyph.height as f32);
                                primitives.push(RenderPrimitive::Quad(RenderQuad {
                                    item,
                                    texture: RenderTexture::GlyphAtlas {
                                        page,
                                        filter: text.options.filter,
                                    },
                                    source_rect: rect,
                                    positions: quad_positions(position, size, transform),
                                    color_mod: text.color,
                                    color_transform: text.color_transform,
                                    state,
                                }));
                            }
                            pen_x += glyph.advance_width;
                        }
                        FontPayload::Bitmap(font_data) => {
                            let scale =
                                text.font_size as f32 / font_data.native_glyph_height_px() as f32;
                            if ch == ' ' {
                                pen_x += font_data.space_advance_px() * scale;
                            } else if let Some(glyph) = font_data.glyph(ch) {
                                if let Some(page) = font_data.page(glyph.page_id()) {
                                    let rect = glyph.rect();
                                    let position = snap_position(
                                        text.options.snap,
                                        vec2(
                                            pen_x + glyph.offset().x * scale,
                                            text.position.y
                                                + line_index as f32 * line_height
                                                + glyph.offset().y * scale,
                                        ),
                                    );
                                    let size =
                                        vec2(rect.width as f32 * scale, rect.height as f32 * scale);
                                    primitives.push(RenderPrimitive::Quad(RenderQuad {
                                        item,
                                        texture: RenderTexture::BitmapFontPage {
                                            page: BitmapFontPageTexture {
                                                font_id: text.font.debug_id(),
                                                page_id: page.id().raw(),
                                                revision: page.revision(),
                                                width: page.dimensions().x,
                                                height: page.dimensions().y,
                                                pixels: page.pixels_arc(),
                                            },
                                            filter: text.options.filter,
                                        },
                                        source_rect: bitmap_rect_to_atlas(rect),
                                        positions: quad_positions(position, size, transform),
                                        color_mod: text.color,
                                        color_transform: text.color_transform,
                                        state,
                                    }));
                                }
                                pen_x += glyph.advance() * scale;
                            } else {
                                pen_x += font_data.default_advance_px() * scale;
                            }
                        }
                    }
                    last = Some(ch);
                }
            }
        });
    });
}

fn bitmap_rect_to_atlas(rect: BitmapGlyphRect) -> AtlasRegionRect {
    AtlasRegionRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn quad_positions(position: Vec2, size: Vec2, transform: Transform2D) -> [Vec2; 4] {
    let x = position.x;
    let y = position.y;
    let w = size.x;
    let h = size.y;
    [
        transform.transform_point(vec2(x, y)),
        transform.transform_point(vec2(x + w, y)),
        transform.transform_point(vec2(x, y + h)),
        transform.transform_point(vec2(x + w, y + h)),
    ]
}

pub(crate) fn prepare_text_glyphs(
    text: &TextItem,
    glyph_cache: &mut HashMap<GlyphKey, CachedGlyph>,
    glyph_pages: &mut Vec<GlyphAtlasPage>,
    next_glyph_page_id: &mut u64,
) {
    text.font.with_ready_payload(|payload| {
        let FontPayload::Ttf(font_data) = payload else {
            return;
        };
        text.with_layout_lines(payload, |lines| {
            for line in lines {
                for ch in line.text.chars() {
                    cached_glyph(
                        glyph_cache,
                        glyph_pages,
                        next_glyph_page_id,
                        font_data,
                        text.font.debug_id(),
                        text.font_size,
                        ch,
                    );
                }
            }
        });
    });
}

fn snap_position(snap: TextSnap, position: Vec2) -> Vec2 {
    match snap {
        TextSnap::Auto | TextSnap::Always => position.floor(),
        TextSnap::Never => position,
    }
}

fn cached_glyph(
    glyph_cache: &mut HashMap<GlyphKey, CachedGlyph>,
    glyph_pages: &mut Vec<GlyphAtlasPage>,
    next_glyph_page_id: &mut u64,
    font_data: &TtfFontData,
    font_id: u64,
    font_size: u32,
    ch: char,
) -> CachedGlyph {
    let key = GlyphKey {
        font_id,
        font_size,
        ch,
    };
    if let Some(glyph) = glyph_cache.get(&key) {
        return glyph.clone();
    }

    let (metrics, bitmap) = font_data.font().rasterize(ch, font_size as f32);
    let mut glyph = CachedGlyph {
        advance_width: metrics.advance_width,
        xmin: metrics.xmin,
        ymin: metrics.ymin,
        width: metrics.width as u32,
        height: metrics.height as u32,
        page_index: 0,
        rect: None,
    };

    if metrics.width > 0
        && metrics.height > 0
        && glyph_fits_atlas(metrics.width as u32, metrics.height as u32)
        && !bitmap.is_empty()
    {
        let (page_index, rect) = allocate_glyph(
            glyph_pages,
            next_glyph_page_id,
            metrics.width as u32,
            metrics.height as u32,
        );
        glyph_pages[page_index].write_alpha_rect(rect, &bitmap);
        glyph.page_index = page_index;
        glyph.rect = Some(rect);
    }

    glyph_cache.insert(key, glyph.clone());
    glyph
}

fn glyph_fits_atlas(width: u32, height: u32) -> bool {
    width
        .checked_add(super::GLYPH_PADDING * 2)
        .is_some_and(|padded_width| padded_width <= GLYPH_ATLAS_SIZE)
        && height
            .checked_add(super::GLYPH_PADDING * 2)
            .is_some_and(|padded_height| padded_height <= GLYPH_ATLAS_SIZE)
}

fn allocate_glyph(
    glyph_pages: &mut Vec<GlyphAtlasPage>,
    next_glyph_page_id: &mut u64,
    width: u32,
    height: u32,
) -> (usize, AtlasRegionRect) {
    for (index, page) in glyph_pages.iter_mut().enumerate() {
        if let Some(rect) = page.allocate(width, height) {
            return (index, rect);
        }
    }

    let id = *next_glyph_page_id;
    *next_glyph_page_id += 1;
    glyph_pages.push(GlyphAtlasPage::new(id, GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE));
    let index = glyph_pages.len() - 1;
    let rect = glyph_pages[index]
        .allocate(width, height)
        .expect("glyph atlas page should fit glyph after size check");
    (index, rect)
}
