//! Ordered primitive extraction from retained renderer items.
//!
//! This module owns the host-facing extraction path: rebuild draw order when
//! dirty, perform bounded TTF preparation immediately before emission, resolve
//! ready texture snapshots, and append backend-neutral primitives into caller
//! owned scratch storage. Extracted meshes share their item's retained
//! geometry and carry its transform, so warmed extraction allocates nothing
//! for meshes either; hosts expand vertices while filling vertex buffers.
//! Images packed in an `Atlas` draw from their atlas page: a sprite samples
//! the image's rectangle in the page, and a mesh maps its UVs onto it, or
//! samples a standalone copy when its UVs repeat or leave the image.
//! Items skipped because their image or font is still loading are noted for
//! `Renderer::has_pending_work`. What an item emits is then culled against
//! the area that can show (`cull.rs`, ADR 0046). A mesh whose image is larger than the
//! maximum texture size is skipped too (it cannot be tiled like a sprite) and
//! logs one warning, so the missing mesh is not a silent mystery.
//!
//! Glyphs are prepared only for layers that could need new ones
//! (`LayerChanges::begin_glyph_preparation`), so a scene full of text that does
//! not change costs no more per frame than one without it.
//!
//! Hidden items, and every item on a hidden layer, are skipped before any of
//! that: they emit nothing, rasterize no glyphs, log no warnings, and do not
//! count as waiting for loads. Their textures are not kept resident; games
//! that must show them without a frame's delay prewarm their sources.

use glam::vec2;

use crate::planning_probe::{measure, ProbePart};
use crate::resources::FontState;
use crate::text::{prepare_text_glyphs, render_text_primitives, TextRenderContext};
use crate::{Image, ImageData, ImageSnapshot, IndexTextureSnapshot, TextureFilter, Transform2D};

use super::super::layer_runs::GlyphCacheKey;
use super::super::mesh::{mesh_transform, Mesh, MeshSource, MeshWrap};
use super::super::sprite::{sprite_quad_positions, SpriteSource};
use super::super::tiles::{intersect, split_quad, Tile, TileBorder, TileSource};
use super::super::{
    ItemId, LayerColor, LayerId, OrderedItem, OrderedItemKind, PrimitiveSink, QuadDraw, RenderMesh,
    RenderPrimitive, RenderQuad, RenderSprite, RenderTexture, Renderer, RendererOutputContext,
    SpriteRegionRect, UvRect,
};
use super::cull::{self, Cull, CullingSink};
use super::source_textures::SourceTextures;
use super::state;

pub(in crate::renderer) fn render_sprites(renderer: &Renderer) -> Vec<RenderSprite> {
    let mut sprites = renderer
        .sprites
        .iter()
        .filter_map(|(item, sprite)| {
            let layer = renderer.layers.get(&sprite.layer)?;
            if !(sprite.visible && layer.visible) {
                return None;
            }
            let (image, image_data, source_rect) = render_source(renderer, &sprite.source)?;
            Some((
                layer.config.priority,
                sprite.z,
                sprite.insertion_order,
                RenderSprite {
                    item: *item,
                    image,
                    image_data,
                    source_rect,
                    position: sprite.position,
                    size: vec2(source_rect.width as f32, source_rect.height as f32)
                        * sprite.effective_scale(),
                    color_mod: sprite.color_mod,
                    color_transform: sprite.color_transform,
                },
            ))
        })
        .collect::<Vec<_>>();

    sprites.sort_by_key(|(priority, z, insertion_order, _)| (*priority, *z, *insertion_order));
    sprites
        .into_iter()
        .map(|(_, _, _, sprite)| sprite)
        .collect()
}

pub(in crate::renderer) fn render_quads_into(renderer: &mut Renderer, quads: &mut Vec<RenderQuad>) {
    let mut primitives = Vec::new();
    render_primitives_into_for_context(
        renderer,
        &mut primitives,
        RendererOutputContext::default_for_viewport(renderer.viewport),
    );
    quads.clear();
    quads.extend(
        primitives
            .into_iter()
            .filter_map(|primitive| match primitive {
                RenderPrimitive::Quad(quad) => Some(quad),
                RenderPrimitive::Mesh(_) => None,
            }),
    );
}

pub(in crate::renderer) fn render_primitives_for_context(
    renderer: &mut Renderer,
    output_context: RendererOutputContext,
) -> Vec<RenderPrimitive> {
    let mut primitives = Vec::new();
    render_primitives_into_for_context(renderer, &mut primitives, output_context);
    primitives
}

/// What a flat extraction found besides its primitives.
pub(crate) struct FlatExtraction {
    pub(crate) culled_items: u32,
    /// Where the upload-only prewarm primitives, after every drawn one, start.
    pub(crate) first_prewarm_primitive: usize,
}

/// Extract every item with layer transforms and layer colors baked in, culled
/// against the screen, then the prewarm primitives.
pub(in crate::renderer) fn render_primitives_into_for_context(
    renderer: &mut Renderer,
    primitives: &mut Vec<RenderPrimitive>,
    output_context: RendererOutputContext,
) -> FlatExtraction {
    primitives.clear();
    renderer.pending.begin_extraction();
    renderer.rebuild_draw_order_if_dirty();
    // Nothing here records which layers draw from which glyph pages, so after a
    // font took them all along, every layer's text is prepared again.
    renderer.runs.unrecorded_flushes = renderer.ttf_glyph_cache.flushes();
    prepare_text_for_rendering(renderer, output_context);
    renderer.apply_dropped_glyph_pages();
    let cull = Cull::screen(renderer.viewport.size);
    let mut culled = 0;
    let space = LayerSpace::Baked;
    for index in 0..renderer.draw_order.spans.len() {
        let span = renderer.draw_order.spans[index];
        let Some(layer) = renderer.layers.get_mut(&span.layer) else {
            continue;
        };
        let items = layer.order.take_items();
        let start = primitives.len();
        if let Some(transform) = extraction_transform(renderer, span.layer, space) {
            let mut sink = CullingSink::new(primitives, cull, None);
            let mut textures = SourceTextures::default();
            for ordered in &items[span.start..span.end] {
                if extract_item(
                    renderer,
                    span.layer,
                    ordered,
                    transform,
                    output_context,
                    &mut textures,
                    &mut sink,
                ) {
                    culled += 1;
                }
            }
        }
        if let Some(layer) = renderer.layers.get_mut(&span.layer) {
            layer.order.return_items(items);
            layer.changes.extracted_flat();
            bake_layer_color(layer.color, &mut primitives[start..]);
        }
    }
    // After every real draw, so draws get the upload budget first.
    let first_prewarm_primitive = primitives.len();
    super::prewarm::append_prewarm_primitives(renderer, primitives);
    FlatExtraction {
        culled_items: culled,
        first_prewarm_primitive,
    }
}

/// Fold a layer color into primitives for this path, which has no per-run
/// uniform to send it in.
fn bake_layer_color(color: LayerColor, primitives: &mut [RenderPrimitive]) {
    if color == LayerColor::identity() {
        return;
    }
    for primitive in primitives {
        let (color_mod, color_transform) = match primitive {
            RenderPrimitive::Quad(quad) => (&mut quad.color_mod, &mut quad.color_transform),
            RenderPrimitive::Mesh(mesh) => (&mut mesh.color_mod, &mut mesh.color_transform),
        };
        (*color_mod, *color_transform) = color.bake(*color_mod, *color_transform);
    }
}

/// Where extracted positions are: with the layer transform baked in, or in
/// layer space for hosts that apply the transform on the GPU
/// (`layer_runs.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::renderer) enum LayerSpace {
    Baked,
    Local,
}

/// The transform to extract a layer's items with, or `None` if the layer is
/// hidden and draws nothing. A run asks once, not once per item.
pub(in crate::renderer) fn extraction_transform(
    renderer: &Renderer,
    layer: LayerId,
    space: LayerSpace,
) -> Option<Transform2D> {
    renderer
        .layers
        .get(&layer)
        .filter(|layer| layer.visible)
        .map(|layer| match space {
            LayerSpace::Baked => layer.transform,
            LayerSpace::Local => Transform2D::identity(),
        })
}

/// Hand one ordered item's primitives to `sink`, which drops those that
/// cannot show (`cull.rs`); returns whether the item was culled. Clips and
/// snapped text always use the layer's real transform; callers pass the
/// identity from `LayerSpace::Local` only for runs without them
/// (`layer_runs::layer_needs_baking`).
pub(in crate::renderer) fn extract_item(
    renderer: &mut Renderer,
    layer: LayerId,
    ordered: &OrderedItem,
    layer_transform: Transform2D,
    output_context: RendererOutputContext,
    textures: &mut SourceTextures,
    sink: &mut CullingSink<'_>,
) -> bool {
    if !item_visible(renderer, ordered) {
        return false;
    }
    sink.begin_item();
    emit_item(
        renderer,
        ordered,
        layer_transform,
        output_context,
        textures,
        sink,
    );
    if !sink.item_emitted() {
        // Nothing to draw: waiting for a file, or clipped off the screen.
        return renderer
            .layers
            .get(&layer)
            .is_some_and(|layer| cull::clipped_away(renderer, ordered.kind, layer));
    }
    sink.item_culled()
}

fn emit_item(
    renderer: &mut Renderer,
    ordered: &OrderedItem,
    layer_transform: Transform2D,
    output_context: RendererOutputContext,
    textures: &mut SourceTextures,
    sink: &mut CullingSink<'_>,
) {
    match ordered.kind {
        OrderedItemKind::Sprite(item) => extract_sprite_quads(
            renderer,
            item,
            ordered.slot,
            layer_transform,
            textures,
            sink,
        ),
        OrderedItemKind::Text(item) => {
            extract_text(renderer, item, layer_transform, output_context, sink)
        }
        OrderedItemKind::Mesh(item) => {
            prepare_standalone_mesh_source(renderer, item);
            if let Some(mesh) = extract_mesh(renderer, item, layer_transform) {
                sink.primitive(RenderPrimitive::Mesh(mesh));
            } else if let Some(size) = oversized_mesh_source(renderer, item) {
                warn_oversized_mesh(renderer, item, size);
            } else if renderer
                .meshes
                .get(&item)
                .is_some_and(|mesh| renderer.source_loading(&mesh_sprite_source(mesh.source)))
            {
                renderer.pending.waiting_on_loads = true;
            }
        }
    }
}

fn item_visible(renderer: &Renderer, ordered: &OrderedItem) -> bool {
    let slot = ordered.slot;
    match ordered.kind {
        OrderedItemKind::Sprite(item) => renderer.sprites.at(slot, item).is_some_and(|s| s.visible),
        OrderedItemKind::Mesh(item) => renderer.meshes.at(slot, item).is_some_and(|m| m.visible),
        OrderedItemKind::Text(item) => renderer.texts.at(slot, item).is_some_and(|t| t.visible),
    }
}

fn extract_text(
    renderer: &mut Renderer,
    item: ItemId,
    transform: Transform2D,
    output_context: RendererOutputContext,
    sink: &mut dyn PrimitiveSink,
) {
    let Some(state) = renderer.texts.get(&item).and_then(|text| {
        let layer = renderer.layers.get(&text.layer)?;
        state::text_state(renderer, text, layer)
    }) else {
        return;
    };
    let owner = renderer.owner.clone();
    let Renderer {
        texts,
        ttf_glyph_cache,
        pending,
        palette_fonts,
        palette_rows,
        ..
    } = renderer;
    let Some(text) = texts.get(&item) else {
        return;
    };
    let font = text.font;
    let palette = palette_fonts
        .get(font)
        .map(|palette_font| crate::renderer::PaletteTextSource {
            font: palette_font,
            rows: palette_rows,
            text_row: text.palette_row,
        });
    owner.with_store(|stores| {
        let payload = match stores.font(font) {
            Some(FontState::Ready(payload)) => payload,
            Some(FontState::Loading | FontState::Installing(_)) => {
                pending.waiting_on_loads = true;
                return;
            }
            _ => return,
        };
        let context = TextRenderContext {
            item,
            output: output_context,
            transform,
            state,
            bitmap_font_id: stores.bitmap_font_texture_id(font),
        };
        measure(ProbePart::TextLayout, || {
            render_text_primitives(text, payload, ttf_glyph_cache, sink, context, palette)
        });
    });
}

pub(in crate::renderer) fn prepare_text_for_rendering(
    renderer: &mut Renderer,
    output_context: RendererOutputContext,
) {
    let scale = output_context.ttf_raster_scale(renderer.ttf_glyph_cache.current_scale());
    renderer.ttf_glyph_cache.begin_frame(
        scale,
        renderer
            .backend_caps
            .max_texture_size
            .x
            .min(renderer.backend_caps.max_texture_size.y),
    );
    renderer.ttf_glyph_cache.mark_busy_pages(&renderer.gpu_uses);
    let mut preparing = std::mem::take(&mut renderer.runs.glyphs_preparing);
    for id in preparing.drain(..) {
        if let Some(layer) = renderer.layers.get_mut(&id) {
            layer.changes.stop_preparing_glyphs();
        }
    }
    renderer.runs.glyphs_preparing = preparing;
    if renderer.texts.is_empty() {
        // No layer has letters to prepare; a text created later marks its
        // layer again.
        take_glyph_marks(renderer, None);
        renderer.ttf_glyph_cache.finish_frame();
        return;
    }
    let owner = renderer.owner.clone();
    let spans = std::mem::take(&mut renderer.draw_order.spans);
    let cache_key = renderer.glyph_cache_key(scale);
    let flushes = renderer.ttf_glyph_cache.flushes();
    let visits = glyph_preparation_runs(renderer, cache_key, spans.len());
    // In draw order, so glyphs are placed the same way from run to run.
    for &index in &visits {
        let span = &spans[index as usize];
        let Some(layer) = renderer.layers.get_mut(&span.layer) else {
            continue;
        };
        // A layer's runs are prepared together, so the first one decides.
        if span.ordinal == 0 {
            layer
                .changes
                .begin_glyph_preparation(layer.visible, cache_key, flushes);
            if layer.changes.preparing_glyphs() {
                renderer.runs.glyphs_preparing.push(span.layer);
            }
        }
        if !layer.changes.preparing_glyphs() {
            continue;
        }
        let layer = &renderer.layers[&span.layer];
        let mut complete = true;
        for ordered in &layer.order.items()[span.start..span.end] {
            let OrderedItemKind::Text(item) = ordered.kind else {
                continue;
            };
            let Some(text) = renderer.texts.at(ordered.slot, item) else {
                continue;
            };
            if !text.visible || state::text_state(renderer, text, layer).is_none() {
                continue;
            }
            owner.with_store(|stores| {
                let Some(FontState::Ready(payload)) = stores.font(text.font) else {
                    // Its glyphs cannot be prepared until it loads.
                    complete = false;
                    return;
                };
                prepare_text_glyphs(text, payload, &mut renderer.ttf_glyph_cache);
            });
        }
        // Whatever the frame's glyph budget left out comes next frame.
        complete &= !renderer.ttf_glyph_cache.budget_exhausted();
        if !complete {
            if let Some(layer) = renderer.layers.get_mut(&span.layer) {
                layer
                    .changes
                    .glyphs_incomplete(&mut renderer.runs.changed_layers);
            }
        }
    }
    renderer.runs.glyph_runs = visits;
    renderer.draw_order.spans = spans;
    renderer.ttf_glyph_cache.finish_frame();
}

/// The runs whose glyphs may need preparing, ascending: every run when the
/// glyph cache key changed, else the runs of the layers marked for glyphs
/// (`changed_layers.rs`), as nothing any other layer's glyph stamp is made
/// from moved. Unmarks those layers; any that stays incomplete is marked
/// again, for the next frame.
fn glyph_preparation_runs(
    renderer: &mut Renderer,
    cache_key: GlyphCacheKey,
    run_count: usize,
) -> Vec<u32> {
    let mut visits = std::mem::take(&mut renderer.runs.glyph_runs);
    visits.clear();
    let every = renderer.runs.glyphs_checked_with != Some(cache_key);
    renderer.runs.glyphs_checked_with = Some(cache_key);
    if every {
        visits.extend(0..run_count as u32);
        take_glyph_marks(renderer, None);
    } else {
        take_glyph_marks(renderer, Some(&mut visits));
    }
    visits.sort_unstable();
    visits
}

/// Empty the list of layers marked for glyph preparation, unmarking them,
/// and add their runs to `visits` when given.
fn take_glyph_marks(renderer: &mut Renderer, mut visits: Option<&mut Vec<u32>>) {
    let marked = renderer.runs.changed_layers.take_glyphs();
    for id in &marked {
        if let Some(layer) = renderer.layers.get_mut(id) {
            layer.changes.marks_mut().glyphs_checked();
            if let Some(visits) = visits.as_deref_mut() {
                visits.extend_from_slice(layer.order.run_indices());
            }
        }
    }
    renderer.runs.changed_layers.return_glyphs(marked);
}

/// Hand on a sprite's quad, or one quad per tile its source rectangle
/// covers when the source is larger than the maximum texture size
/// (`tiles.rs`). The quad borrows its texture from `textures`.
fn extract_sprite_quads(
    renderer: &mut Renderer,
    item: ItemId,
    slot: u32,
    layer_transform: Transform2D,
    textures: &mut SourceTextures,
    sink: &mut dyn PrimitiveSink,
) {
    let quad = match emit_sprite_quad(renderer, item, slot, layer_transform, textures, sink) {
        SpriteQuad::Sent => return,
        SpriteQuad::Tiled(quad) => quad,
        SpriteQuad::Missing => {
            if renderer
                .sprites
                .at(slot, item)
                .is_some_and(|sprite| renderer.source_loading(&sprite.source))
            {
                renderer.pending.waiting_on_loads = true;
            }
            return;
        }
    };
    let Some(source) = tile_source(&quad.texture) else {
        return;
    };
    // A source that cannot be tiled (out of memory or texture ids) draws
    // nothing rather than a texture the GPU would reject.
    let Ok(tiles) = renderer.tiles.tiles(source) else {
        return;
    };
    for tile in &tiles.tiles {
        let Some(part) = intersect(quad.source_rect, tile.rect) else {
            continue;
        };
        sink.primitive(RenderPrimitive::Quad(RenderQuad {
            item,
            texture: tile_texture(&quad.texture, tile),
            source_rect: tile.texture_rect(part),
            positions: split_quad(quad.positions, quad.source_rect, part),
            color_mod: quad.color_mod,
            color_transform: quad.color_transform,
            state: quad.state,
        }));
    }
}

/// What became of a sprite's quad. Only returned, never kept, so the size
/// of `Tiled` costs nothing that boxing it, an allocation per tiled sprite,
/// would save.
#[allow(clippy::large_enum_variant)]
enum SpriteQuad {
    /// Handed to the sink.
    Sent,
    /// Its texture is larger than one GPU texture: the caller splits it
    /// into tiles.
    Tiled(RenderQuad),
    /// The sprite, its layer or its texture isn't there, or a clip leaves
    /// nothing of it.
    Missing,
}

/// Hand a sprite's whole quad to `sink`, unless its texture needs tiles.
fn emit_sprite_quad(
    renderer: &Renderer,
    item: ItemId,
    slot: u32,
    layer_transform: Transform2D,
    textures: &mut SourceTextures,
    sink: &mut dyn PrimitiveSink,
) -> SpriteQuad {
    let Some(sprite) = renderer.sprites.at(slot, item) else {
        return SpriteQuad::Missing;
    };
    let Some(layer) = renderer.layers.get(&sprite.layer) else {
        return SpriteQuad::Missing;
    };
    let Some(lent) = textures.sprite_texture(renderer, &sprite.source) else {
        return SpriteQuad::Missing;
    };
    let Some(state) = state::sprite_state(renderer, sprite, layer) else {
        return SpriteQuad::Missing;
    };
    let quad = QuadDraw {
        item,
        texture: lent.texture,
        source_rect: lent.source_rect,
        positions: sprite_quad_positions(sprite, lent.source_rect, layer_transform),
        color_mod: sprite.color_mod,
        color_transform: sprite.color_transform,
        state,
    };
    if lent.tiled {
        return SpriteQuad::Tiled(quad.to_render_quad());
    }
    sink.quad(&quad);
    SpriteQuad::Sent
}

/// The texels a quad samples, as a tiling source; text pages never need tiles.
/// A linearly filtered image's tiles hold their neighbors' texels past each
/// join.
pub(super) fn tile_source(texture: &RenderTexture) -> Option<TileSource<'_>> {
    match texture {
        RenderTexture::Image {
            snapshot, filter, ..
        } => Some(TileSource::whole(
            snapshot.id,
            snapshot.revision,
            snapshot.width,
            snapshot.height,
            4,
            &snapshot.pixels,
            match filter {
                TextureFilter::Nearest => TileBorder::None,
                TextureFilter::Linear => TileBorder::Neighbors,
            },
        )),
        RenderTexture::Indexed { indices, .. } => Some(TileSource::whole(
            indices.id,
            indices.revision,
            indices.width,
            indices.height,
            1,
            &indices.indices,
            TileBorder::None,
        )),
        RenderTexture::GlyphAtlas { .. } | RenderTexture::BitmapFontPage { .. } => None,
    }
}

pub(super) fn tile_texture(texture: &RenderTexture, tile: &Tile) -> RenderTexture {
    match texture {
        RenderTexture::Image { filter, alpha, .. } => RenderTexture::Image {
            snapshot: ImageSnapshot {
                changes: Default::default(),
                id: tile.texture_id,
                revision: 0,
                width: tile.size.x,
                height: tile.size.y,
                pixels: tile.pixels.clone().into(),
            },
            filter: *filter,
            alpha: *alpha,
        },
        RenderTexture::Indexed {
            palette,
            palette_row,
            ..
        } => RenderTexture::Indexed {
            indices: IndexTextureSnapshot {
                changes: Default::default(),
                id: tile.texture_id,
                revision: 0,
                width: tile.size.x,
                height: tile.size.y,
                indices: tile.pixels.clone().into(),
            },
            palette: palette.clone(),
            palette_row: *palette_row,
        },
        other => other.clone(),
    }
}

/// What decides whether a mesh samples its source's texture or a copy of
/// it: how it wraps, and whether its UVs stay within 0..=1.
#[derive(Debug, Clone, Copy)]
pub(in crate::renderer) struct MeshSampling {
    pub(in crate::renderer) wrap: MeshWrap,
    pub(in crate::renderer) uvs_in_unit_range: bool,
}

impl MeshSampling {
    fn of(mesh: &Mesh) -> Self {
        Self {
            wrap: mesh.wrap,
            uvs_in_unit_range: mesh.geometry.uvs_in_unit_range(),
        }
    }

    /// Whether a mesh must sample a packed source from a texture of its own:
    /// an atlas page holds other images around it, which repeating or
    /// clamping outside the image's UV range would show.
    fn needs_standalone_source(self) -> bool {
        self.wrap.repeats() || !self.uvs_in_unit_range
    }

    /// The copy of an image a mesh samples instead of the image's texture,
    /// by its border, if it needs one. A repeating mesh filtering linearly
    /// needs a copy bordered with the image's opposite edges along the axes
    /// that repeat, packed or not: clamping hardware would not blend across
    /// the repeat, and repeating hardware cannot sample sizes that aren't
    /// powers of two everywhere (GLES 2, WebGL 1).
    fn image_copy(self, packed: bool, filter: TextureFilter) -> Option<TileBorder> {
        if self.wrap.repeats() && filter == TextureFilter::Linear {
            return Some(TileBorder::Wrapped(self.wrap));
        }
        (packed && self.needs_standalone_source()).then_some(TileBorder::None)
    }
}

/// Make the standalone copy of a packed image that a mesh needs, before
/// extraction borrows the renderer.
fn prepare_standalone_mesh_source(renderer: &mut Renderer, item: ItemId) {
    let Some(mesh) = renderer.meshes.get(&item) else {
        return;
    };
    let (source, sampling) = (mesh.source, MeshSampling::of(mesh));
    prepare_mesh_copy(renderer, source, sampling);
}

/// Make the copy of `source` that a mesh sampling it as `sampling` draws
/// from, if it needs one (`MeshSampling::needs_standalone_source`). Copies
/// are kept per source and border, so this costs a lookup once made.
pub(in crate::renderer) fn prepare_mesh_copy(
    renderer: &mut Renderer,
    source: MeshSource,
    sampling: MeshSampling,
) {
    if !sampling.needs_standalone_source() {
        return;
    }
    // A failed copy leaves no tile, and extraction then skips the mesh.
    match source {
        MeshSource::PaletteVariant(variant) => {
            let Some(source) = renderer.palette_variant_texture(variant) else {
                return;
            };
            if !source.is_atlased() {
                return;
            }
            let _ = renderer.tiles.tiles(TileSource {
                texture_id: source.image_texture_id,
                revision: 0,
                width: source.rect.width,
                height: source.rect.height,
                bytes_per_texel: 1,
                pixels: &source.indices.indices,
                stride: source.indices.width,
                origin: glam::uvec2(source.rect.x, source.rect.y),
                border: TileBorder::None,
            });
        }
        MeshSource::Image(image) => {
            let Some((page, rect)) = renderer.image_ready_texture(image) else {
                return;
            };
            let Some(filter) = renderer
                .image_ready_sampling(image)
                .map(|image| image.filter)
            else {
                return;
            };
            let packed = rect.width != page.width || rect.height != page.height;
            let Some(border) = sampling.image_copy(packed, filter) else {
                return;
            };
            // A mesh draws nothing from an image too large for one texture.
            if renderer.tiles.needs_tiles(rect.width, rect.height) {
                return;
            }
            let Some(texture_id) = renderer.image_texture_id(image) else {
                return;
            };
            // An image on its own is its texture, which changes revision when
            // its pixels do; a packed one doesn't change.
            let revision = if packed { 0 } else { page.revision };
            let _ = renderer.tiles.tiles(TileSource {
                texture_id,
                revision,
                width: rect.width,
                height: rect.height,
                bytes_per_texel: 4,
                pixels: &page.pixels,
                stride: page.width,
                origin: glam::uvec2(rect.x, rect.y),
                border,
            });
        }
        // Region meshes must keep their UVs in 0..=1 without repeat.
        MeshSource::SpriteRegion(_) => {}
    }
}

/// The sprite source a mesh samples, for readiness checks shared with
/// sprites.
pub(in crate::renderer) fn mesh_sprite_source(source: MeshSource) -> SpriteSource {
    match source {
        MeshSource::Image(image) => SpriteSource::Image(image),
        MeshSource::SpriteRegion(region) => SpriteSource::SpriteRegion(region),
        MeshSource::PaletteVariant(variant) => SpriteSource::PaletteVariant(variant),
    }
}

fn extract_mesh(
    renderer: &Renderer,
    item: ItemId,
    layer_transform: Transform2D,
) -> Option<RenderMesh> {
    let mesh = renderer.meshes.get(&item)?;
    let layer = renderer.layers.get(&mesh.layer)?;
    let state = state::mesh_state(renderer, mesh, layer)?;
    let MeshTexture {
        texture,
        uv_rect,
        repeat_rect,
    } = mesh_source_texture(renderer, mesh.source, MeshSampling::of(mesh))?;
    // Mesh UVs may cross tile edges, so meshes cannot draw tiled sources.
    if oversized_source(renderer, &texture).is_some() {
        return None;
    }
    Some(RenderMesh {
        item,
        texture,
        wrap: mesh.wrap,
        geometry: mesh.geometry.clone(),
        transform: mesh_transform(mesh, layer_transform),
        uv_rect,
        repeat_rect,
        color_mod: mesh.color_mod,
        color_transform: mesh.color_transform,
        state,
    })
}

/// The size of a ready mesh source too large for one texture, if it is.
fn oversized_mesh_source(renderer: &Renderer, item: ItemId) -> Option<glam::UVec2> {
    let mesh = renderer.meshes.get(&item)?;
    let texture = mesh_source_texture(renderer, mesh.source, MeshSampling::of(mesh))?.texture;
    oversized_source(renderer, &texture)
}

fn oversized_source(renderer: &Renderer, texture: &RenderTexture) -> Option<glam::UVec2> {
    tile_source(texture)
        .filter(|source| renderer.tiles.needs_tiles(source.width, source.height))
        .map(|source| glam::uvec2(source.width, source.height))
}

#[cfg(test)]
impl Renderer {
    pub(crate) fn mesh_warned_oversized(&self, item: ItemId) -> bool {
        self.meshes
            .get(&item)
            .is_some_and(|mesh| mesh.warned_oversized)
    }

    /// TTF glyphs rasterized by the last extraction.
    pub(crate) fn glyphs_rasterized(&self) -> u32 {
        self.ttf_glyph_cache.diagnostics().glyph_rasterizations
    }
}

/// Log, once per mesh and source, why the mesh draws nothing.
fn warn_oversized_mesh(renderer: &mut Renderer, item: ItemId, size: glam::UVec2) {
    let max = renderer.max_texture_size();
    let Some(mesh) = renderer.meshes.get_mut(&item) else {
        return;
    };
    if mesh.warned_oversized {
        return;
    }
    mesh.warned_oversized = true;
    log::warn!(
        "mesh {} draws nothing: its image is {}x{}, larger than this GPU's maximum texture \
         size of {max}; shrink the image to fit (ImageData::shrunk_to_fit) or split the mesh",
        item.raw(),
        size.x,
        size.y,
    );
}

/// The region `rect` of an image that lies at `origin` of its texture.
fn offset_rect(rect: SpriteRegionRect, origin: SpriteRegionRect) -> SpriteRegionRect {
    SpriteRegionRect {
        x: origin.x + rect.x,
        y: origin.y + rect.y,
        ..rect
    }
}

fn uv_rect(rect: SpriteRegionRect, texture_width: u32, texture_height: u32) -> UvRect {
    let (width, height) = (texture_width as f32, texture_height as f32);
    UvRect {
        x: rect.x as f32 / width,
        y: rect.y as f32 / height,
        width: rect.width as f32 / width,
        height: rect.height as f32 / height,
    }
}

fn render_source(
    renderer: &Renderer,
    source: &SpriteSource,
) -> Option<(Image, ImageData, SpriteRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let image_data = renderer.image_ready_data(*image)?;
            let (width, height) = image_data.dimensions();
            let source_rect = SpriteRegionRect::new(0, 0, width, height).ok()?;
            Some((*image, image_data, source_rect))
        }
        SpriteSource::SpriteRegion(region) => {
            let (image, rect, readiness) = renderer.sprite_region_source(*region)?;
            if !matches!(readiness, crate::resources::SpriteRegionReadiness::Ready) {
                return None;
            }
            let image_data = renderer.image_ready_data(image)?;
            Some((image, image_data, rect))
        }
        SpriteSource::PaletteVariant(_) => None,
    }
}

pub(super) fn render_source_texture(
    renderer: &Renderer,
    source: &SpriteSource,
) -> Option<(RenderTexture, SpriteRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let (snapshot, rect) = renderer.image_ready_texture(*image)?;
            Some((image_texture(renderer, *image, snapshot)?, rect))
        }
        SpriteSource::SpriteRegion(region) => {
            let (image, rect, readiness) = renderer.sprite_region_source(*region)?;
            if !matches!(readiness, crate::resources::SpriteRegionReadiness::Ready) {
                return None;
            }
            let (snapshot, origin) = renderer.image_ready_texture(image)?;
            Some((
                image_texture(renderer, image, snapshot)?,
                offset_rect(rect, origin),
            ))
        }
        SpriteSource::PaletteVariant(variant) => {
            let source = renderer.palette_variant_texture(*variant)?;
            Some((
                RenderTexture::Indexed {
                    indices: source.indices,
                    palette: source.palette,
                    palette_row: source.palette_row,
                },
                source.rect,
            ))
        }
    }
}

/// How `image`'s texels in `snapshot` are drawn: with the filter and alpha
/// mode its `ImageData` chose.
fn image_texture(
    renderer: &Renderer,
    image: Image,
    snapshot: ImageSnapshot,
) -> Option<RenderTexture> {
    let sampling = renderer.image_ready_sampling(image)?;
    Some(RenderTexture::Image {
        snapshot,
        filter: sampling.filter,
        alpha: sampling.alpha,
    })
}

/// What a mesh samples: a texture, where its UVs map in it, and the part of
/// it a repeat covers (`RenderMesh::repeat_rect`).
struct MeshTexture {
    texture: RenderTexture,
    uv_rect: UvRect,
    repeat_rect: UvRect,
}

impl MeshTexture {
    fn new(texture: RenderTexture, uv_rect: UvRect) -> Self {
        Self {
            texture,
            uv_rect,
            repeat_rect: UvRect::WHOLE,
        }
    }
}

/// The texture a mesh of `source` sampling as `sampling` draws from, once
/// `prepare_mesh_copy` has made any copy it needs; `None` until then, or
/// while the source isn't ready.
pub(in crate::renderer) fn mesh_texture(
    renderer: &Renderer,
    source: MeshSource,
    sampling: MeshSampling,
) -> Option<RenderTexture> {
    mesh_source_texture(renderer, source, sampling).map(|mesh| mesh.texture)
}

fn mesh_source_texture(
    renderer: &Renderer,
    source: MeshSource,
    sampling: MeshSampling,
) -> Option<MeshTexture> {
    match source {
        MeshSource::Image(image) => {
            let (snapshot, rect) = renderer.image_ready_texture(image)?;
            let packed = rect.width != snapshot.width || rect.height != snapshot.height;
            let filter = renderer.image_ready_sampling(image)?.filter;
            if let Some(border) = sampling.image_copy(packed, filter) {
                // The copy `prepare_mesh_copy` made.
                let [tile] = renderer
                    .tiles
                    .get(renderer.image_texture_id(image)?, border)?
                    .tiles
                    .as_slice()
                else {
                    return None;
                };
                let copy = ImageSnapshot {
                    changes: Default::default(),
                    id: tile.texture_id,
                    revision: 0,
                    width: tile.size.x,
                    height: tile.size.y,
                    pixels: tile.pixels.clone().into(),
                };
                return Some(MeshTexture {
                    repeat_rect: tile.own_uv_rect(),
                    ..MeshTexture::new(image_texture(renderer, image, copy)?, UvRect::WHOLE)
                });
            }
            let uv = uv_rect(rect, snapshot.width, snapshot.height);
            Some(MeshTexture::new(
                image_texture(renderer, image, snapshot)?,
                uv,
            ))
        }
        MeshSource::SpriteRegion(region) => {
            let (image, rect, readiness) = renderer.sprite_region_source(region)?;
            if !matches!(readiness, crate::resources::SpriteRegionReadiness::Ready) {
                return None;
            }
            let (snapshot, origin) = renderer.image_ready_texture(image)?;
            let uv = uv_rect(offset_rect(rect, origin), snapshot.width, snapshot.height);
            Some(MeshTexture::new(
                image_texture(renderer, image, snapshot)?,
                uv,
            ))
        }
        MeshSource::PaletteVariant(variant) => {
            let source = renderer.palette_variant_texture(variant)?;
            let whole = UvRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            };
            if !source.is_atlased() {
                let texture = RenderTexture::Indexed {
                    indices: source.indices,
                    palette: source.palette,
                    palette_row: source.palette_row,
                };
                return Some(MeshTexture::new(texture, whole));
            }
            if sampling.needs_standalone_source() {
                // The copy `prepare_mesh_copy` made.
                let [tile] = renderer
                    .tiles
                    .get(source.image_texture_id, TileBorder::None)?
                    .tiles
                    .as_slice()
                else {
                    return None;
                };
                let indices = IndexTextureSnapshot {
                    changes: Default::default(),
                    id: tile.texture_id,
                    revision: 0,
                    width: tile.size.x,
                    height: tile.size.y,
                    indices: tile.pixels.clone().into(),
                };
                let texture = RenderTexture::Indexed {
                    indices,
                    palette: source.palette,
                    palette_row: source.palette_row,
                };
                return Some(MeshTexture::new(texture, whole));
            }
            let (page_width, page_height) =
                (source.indices.width as f32, source.indices.height as f32);
            let uv = UvRect {
                x: source.rect.x as f32 / page_width,
                y: source.rect.y as f32 / page_height,
                width: source.rect.width as f32 / page_width,
                height: source.rect.height as f32 / page_height,
            };
            let texture = RenderTexture::Indexed {
                indices: source.indices,
                palette: source.palette,
                palette_row: source.palette_row,
            };
            Some(MeshTexture::new(texture, uv))
        }
    }
}
