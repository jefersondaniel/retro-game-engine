//! Text render-quad extraction.
//!
//! This module converts retained `TextItem` state into backend-neutral
//! `RenderQuad`s. TTF rasterization, scale residency, and atlas page budgeting
//! live in `text::glyph_cache`; extraction here only looks up prepared glyphs
//! and emits vertex data in retained draw order.

use glam::{vec2, Vec2};

use crate::renderer::{
    BitmapFontPageTexture, ItemId, PaletteTextSource, RenderPrimitive, RenderPrimitiveState,
    RenderQuad, RenderTexture, RendererOutputContext, SpriteRegionRect,
};
use crate::text::{line_metrics, LineMetrics, TextAlign, TextItem, TextSnap, TtfGlyphCache};
use crate::{BitmapGlyphRect, FontPayload, Transform2D};

#[derive(Clone, Copy)]
pub(crate) struct TextRenderContext {
    pub(crate) item: ItemId,
    pub(crate) output: RendererOutputContext,
    pub(crate) transform: Transform2D,
    pub(crate) state: RenderPrimitiveState,
    pub(crate) bitmap_font_id: Option<u64>,
}

pub(crate) fn render_text_primitives(
    text: &TextItem,
    payload: &FontPayload,
    glyph_cache: &mut TtfGlyphCache,
    primitives: &mut Vec<RenderPrimitive>,
    context: TextRenderContext,
    palette: Option<PaletteTextSource<'_>>,
) {
    let TextRenderContext {
        item,
        output: output_context,
        transform,
        state,
        bitmap_font_id,
    } = context;
    let LineMetrics {
        ascent,
        line_height,
    } = line_metrics(payload, text.font_size);
    let transform = transform * text.local_transform();
    // The texture of the page the last letter came from: letters of one
    // text are nearly always on one page.
    let mut last_page: Option<(u32, RenderTexture)> = None;

    text.with_layout_lines(payload, |lines| {
        let ttf_scale = match payload {
            FontPayload::Ttf(_) => {
                glyph_cache.scale_for_text(text.font.debug_id(), text.font_size, lines)
            }
            FontPayload::Bitmap(_) => None,
        };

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
                    FontPayload::Ttf(_) => {
                        let Some(scale) = ttf_scale else {
                            return;
                        };
                        let Some(glyph) =
                            glyph_cache.glyph(text.font.debug_id(), text.font_size, scale, ch)
                        else {
                            return;
                        };
                        if let Some(rect) = glyph.rect {
                            let Some(page) = glyph_cache.page_texture(scale, glyph.page_index)
                            else {
                                return;
                            };
                            let position = vec2(
                                pen_x + glyph.xmin,
                                baseline_y - glyph.ymin - glyph.height_logical,
                            );
                            let size = vec2(glyph.width_logical, glyph.height_logical);
                            let positions = snap_quad_positions(
                                text.options.snap,
                                quad_positions(position, size, transform),
                                output_context,
                            );
                            primitives.push(RenderPrimitive::Quad(RenderQuad {
                                item,
                                texture: RenderTexture::GlyphAtlas {
                                    page,
                                    filter: text.options.filter,
                                },
                                source_rect: rect,
                                positions,
                                color_mod: text.color,
                                color_transform: text.color_transform,
                                state,
                            }));
                        }
                        pen_x += glyph.advance_width;
                    }
                    FontPayload::Bitmap(font_data) => {
                        let Some(font_id) = bitmap_font_id else {
                            return;
                        };
                        let scale =
                            text.font_size as f32 / font_data.native_glyph_height_px() as f32;
                        if ch == ' ' {
                            pen_x += font_data.space_advance_px() * scale;
                        } else if let Some(glyph) = font_data.glyph(ch) {
                            if let Some(page) = font_data.page(glyph.page_id()) {
                                let page_id = page.id().raw();
                                let texture = match (&palette, &last_page) {
                                    (_, Some((id, texture))) if *id == page_id => {
                                        Some(texture.clone())
                                    }
                                    (Some(palette), _) => palette.texture(page_id),
                                    (None, _) => Some(RenderTexture::BitmapFontPage {
                                        page: BitmapFontPageTexture {
                                            font_id,
                                            page_id,
                                            revision: page.revision(),
                                            width: page.dimensions().x,
                                            height: page.dimensions().y,
                                            pixels: page.pixels_arc(),
                                        },
                                        filter: text.options.filter,
                                        alpha: page.alpha_mode(),
                                    }),
                                };
                                let Some(texture) = texture else {
                                    return;
                                };
                                last_page = Some((page_id, texture.clone()));
                                let rect = glyph.rect();
                                let position = vec2(
                                    pen_x + glyph.offset().x * scale,
                                    text.position.y
                                        + line_index as f32 * line_height
                                        + glyph.offset().y * scale,
                                );
                                let size =
                                    vec2(rect.width as f32 * scale, rect.height as f32 * scale);
                                let positions = snap_quad_positions(
                                    text.options.snap,
                                    quad_positions(position, size, transform),
                                    output_context,
                                );
                                primitives.push(RenderPrimitive::Quad(RenderQuad {
                                    item,
                                    texture,
                                    source_rect: bitmap_rect_to_atlas(rect),
                                    positions,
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
}

fn bitmap_rect_to_atlas(rect: BitmapGlyphRect) -> SpriteRegionRect {
    SpriteRegionRect {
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
    payload: &FontPayload,
    glyph_cache: &mut TtfGlyphCache,
) {
    let FontPayload::Ttf(font_data) = payload else {
        return;
    };
    text.with_layout_lines(payload, |lines| {
        glyph_cache.prepare_text(font_data, text.font.debug_id(), text.font_size, lines);
    });
}

fn snap_quad_positions(
    snap: TextSnap,
    positions: [Vec2; 4],
    output_context: RendererOutputContext,
) -> [Vec2; 4] {
    match snap {
        TextSnap::Auto | TextSnap::Always => output_context.snap_quad_origin(positions),
        TextSnap::Never => positions,
    }
}
