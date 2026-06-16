//! Ordered primitive extraction from retained renderer items.
//!
//! This module owns the host-facing extraction path: rebuild draw order when
//! dirty, perform bounded TTF preparation immediately before emission, resolve
//! ready texture snapshots, and append backend-neutral primitives into caller
//! owned scratch storage. It intentionally preserves current mesh allocation
//! behavior: extracted `RenderMesh` values own fresh vertex/index vectors until a
//! later storage redesign changes that contract.

use glam::vec2;

use crate::text::{prepare_text_glyphs, render_text_primitives};
use crate::{Image, ImageData, ImageSnapshot};

use super::super::mesh::{mesh_transform, MeshSource};
use super::super::sprite::{sprite_quad_positions, SpriteSource};
use super::super::{
    AtlasRegionRect, ItemId, OrderedItemKind, RenderMesh, RenderPrimitive, RenderQuad,
    RenderSprite, RenderTexture, RenderVertex, Renderer, RendererOutputContext, TextureFilter,
};
use super::state;

pub(in crate::renderer) fn render_sprites(renderer: &Renderer) -> Vec<RenderSprite> {
    let mut sprites = renderer
        .sprites
        .iter()
        .filter_map(|(item, sprite)| {
            let layer = renderer.layers.get(&sprite.layer)?;
            let (image, image_data, source_rect) = render_source(&sprite.source)?;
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

pub(in crate::renderer) fn render_primitives_into_for_context(
    renderer: &mut Renderer,
    primitives: &mut Vec<RenderPrimitive>,
    output_context: RendererOutputContext,
) {
    primitives.clear();
    renderer.rebuild_render_order_if_dirty();
    prepare_text_for_rendering(renderer, output_context);

    for index in 0..renderer.render_order.len() {
        let ordered = renderer.render_order[index];
        match ordered.kind {
            OrderedItemKind::Sprite(item) => {
                if let Some(quad) = extract_sprite_quad(renderer, item) {
                    primitives.push(RenderPrimitive::Quad(quad));
                }
            }
            OrderedItemKind::Text(item) => {
                let Some((transform, state)) = renderer.texts.get(&item).and_then(|text| {
                    let layer = renderer.layers.get(&text.layer)?;
                    let state = state::text_state(renderer, text, layer)?;
                    Some((layer.transform, state))
                }) else {
                    continue;
                };
                let Renderer {
                    texts,
                    ttf_glyph_cache,
                    ..
                } = renderer;
                let Some(text) = texts.get(&item) else {
                    continue;
                };
                render_text_primitives(
                    item,
                    text,
                    ttf_glyph_cache,
                    output_context,
                    transform,
                    state,
                    primitives,
                );
            }
            OrderedItemKind::Mesh(item) => {
                if let Some(mesh) = extract_mesh(renderer, item) {
                    primitives.push(RenderPrimitive::Mesh(mesh));
                }
            }
        }
    }
}

fn prepare_text_for_rendering(renderer: &mut Renderer, output_context: RendererOutputContext) {
    let scale = output_context.ttf_raster_scale(renderer.ttf_glyph_cache.current_scale());
    renderer.ttf_glyph_cache.begin_frame(
        scale,
        renderer
            .backend_caps
            .max_texture_size
            .x
            .min(renderer.backend_caps.max_texture_size.y),
    );
    for ordered in &renderer.render_order {
        let OrderedItemKind::Text(item) = ordered.kind else {
            continue;
        };
        let Some(text) = renderer.texts.get(&item) else {
            continue;
        };
        let Some(layer) = renderer.layers.get(&text.layer) else {
            continue;
        };
        if state::text_state(renderer, text, layer).is_none() {
            continue;
        }
        prepare_text_glyphs(text, &mut renderer.ttf_glyph_cache);
    }
    renderer.ttf_glyph_cache.finish_frame();
}

fn extract_sprite_quad(renderer: &Renderer, item: ItemId) -> Option<RenderQuad> {
    let sprite = renderer.sprites.get(&item)?;
    let layer = renderer.layers.get(&sprite.layer)?;
    let (snapshot, source_rect) = render_source_snapshot(&sprite.source)?;
    let layer_transform = layer.transform;
    let state = state::sprite_state(renderer, sprite, layer)?;
    Some(RenderQuad {
        item,
        texture: render_texture(&sprite.source, snapshot),
        source_rect,
        positions: sprite_quad_positions(sprite, source_rect, layer_transform),
        color_mod: sprite.color_mod,
        color_transform: sprite.color_transform,
        state,
    })
}

fn extract_mesh(renderer: &Renderer, item: ItemId) -> Option<RenderMesh> {
    let mesh = renderer.meshes.get(&item)?;
    let layer = renderer.layers.get(&mesh.layer)?;
    let layer_transform = layer.transform;
    let state = state::mesh_state(renderer, mesh, layer)?;
    let (texture, uv_rect) = mesh_source_texture(mesh.source)?;
    let transform = mesh_transform(mesh, layer_transform);
    let mut vertices = Vec::new();
    vertices.try_reserve(mesh.geometry.vertices().len()).ok()?;
    for vertex in mesh.geometry.vertices() {
        let uv = vec2(
            uv_rect.x + vertex.uv.x * uv_rect.width,
            uv_rect.y + vertex.uv.y * uv_rect.height,
        );
        vertices.push(RenderVertex {
            position: transform.transform_point(vertex.position),
            uv,
            color: vertex.color.modulate(mesh.color_mod),
            color_transform: mesh.color_transform,
        });
    }
    Some(RenderMesh {
        item,
        texture,
        wrap: mesh.wrap,
        vertices,
        indices: mesh.geometry.indices().to_vec(),
        state,
    })
}

fn render_source(source: &SpriteSource) -> Option<(Image, ImageData, AtlasRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let image_data = image.ready_data()?;
            let (width, height) = image_data.dimensions();
            let source_rect = AtlasRegionRect::new(0, 0, width, height).ok()?;
            Some((*image, image_data, source_rect))
        }
        SpriteSource::AtlasRegion(region) => {
            region.validate_if_possible();
            if !region.is_ready() {
                return None;
            }
            let image = region.source_image()?;
            let image_data = image.ready_data()?;
            Some((image, image_data, region.rect()))
        }
        SpriteSource::PaletteVariant(_) => None,
    }
}

fn render_source_snapshot(source: &SpriteSource) -> Option<(ImageSnapshot, AtlasRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let snapshot = image.ready_snapshot_for_render()?;
            let source_rect = AtlasRegionRect::new(0, 0, snapshot.width, snapshot.height).ok()?;
            Some((snapshot, source_rect))
        }
        SpriteSource::AtlasRegion(region) => {
            region.validate_if_possible();
            if !region.is_ready() {
                return None;
            }
            let snapshot = region.source_image()?.ready_snapshot_for_render()?;
            Some((snapshot, region.rect()))
        }
        SpriteSource::PaletteVariant(variant) => {
            let (snapshot, _revision) = variant.ready_snapshot()?;
            let source_rect = AtlasRegionRect::new(0, 0, snapshot.width, snapshot.height).ok()?;
            Some((snapshot, source_rect))
        }
    }
}

fn render_texture(source: &SpriteSource, snapshot: ImageSnapshot) -> RenderTexture {
    match source {
        SpriteSource::PaletteVariant(variant) => RenderTexture::PaletteVariant {
            revision: variant
                .ready_snapshot()
                .map(|(_, revision)| revision)
                .unwrap_or_default(),
            snapshot,
            filter: TextureFilter::Nearest,
        },
        SpriteSource::Image(_) | SpriteSource::AtlasRegion(_) => RenderTexture::Image {
            snapshot,
            filter: TextureFilter::Nearest,
        },
    }
}

#[derive(Debug, Clone, Copy)]
struct SourceUvRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn mesh_source_texture(source: MeshSource) -> Option<(RenderTexture, SourceUvRect)> {
    match source {
        MeshSource::Image(image) => {
            let snapshot = image.ready_snapshot_for_render()?;
            Some((
                RenderTexture::Image {
                    snapshot,
                    filter: TextureFilter::Nearest,
                },
                SourceUvRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
            ))
        }
        MeshSource::AtlasRegion(region) => {
            region.validate_if_possible();
            if !region.is_ready() {
                return None;
            }
            let snapshot = region.source_image()?.ready_snapshot_for_render()?;
            let rect = region.rect();
            let texture_width = snapshot.width as f32;
            let texture_height = snapshot.height as f32;
            Some((
                RenderTexture::Image {
                    snapshot,
                    filter: TextureFilter::Nearest,
                },
                SourceUvRect {
                    x: rect.x as f32 / texture_width,
                    y: rect.y as f32 / texture_height,
                    width: rect.width as f32 / texture_width,
                    height: rect.height as f32 / texture_height,
                },
            ))
        }
        MeshSource::PaletteVariant(variant) => {
            let (snapshot, revision) = variant.ready_snapshot()?;
            Some((
                RenderTexture::PaletteVariant {
                    snapshot,
                    revision,
                    filter: TextureFilter::Nearest,
                },
                SourceUvRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
            ))
        }
    }
}
