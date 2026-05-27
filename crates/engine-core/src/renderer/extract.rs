//! Primitive extraction helpers shared by retained renderer item paths.
//!
//! This module holds cross-item extraction policy that should not live in the
//! public `Renderer` lifecycle surface: resolving retained item/layer clips into
//! conservative screen-space scissor state and composing per-item draw state.
//! Drawable-specific source readiness and vertex emission stay in their sprite,
//! mesh, and text modules or in the focused extraction methods that call here.

use crate::text::TextItem;
use crate::Transform2D;

use super::draw_state::{resolve_item_clip, resolve_layer_clip};
use super::mesh::{mesh_local_transform, Mesh};
use super::sprite::{sprite_local_transform, Sprite};
use super::{BlendMode, ItemClip, Layer, RenderPrimitiveState, Renderer};

pub(super) fn sprite_state(
    renderer: &Renderer,
    sprite: &Sprite,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    let item_transform = layer.transform * sprite_local_transform(sprite);
    resolve_state(renderer, sprite.blend, sprite.clip, item_transform, layer)
}

pub(super) fn mesh_state(
    renderer: &Renderer,
    mesh: &Mesh,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    let item_transform = layer.transform * mesh_local_transform(mesh);
    resolve_state(renderer, mesh.blend, mesh.clip, item_transform, layer)
}

pub(super) fn text_state(
    renderer: &Renderer,
    text: &TextItem,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    let item_transform = layer.transform * Transform2D::translation(text.position);
    resolve_state(renderer, text.blend, text.clip, item_transform, layer)
}

fn resolve_state(
    renderer: &Renderer,
    blend: BlendMode,
    item_clip: Option<ItemClip>,
    item_transform: Transform2D,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    let viewport = renderer.viewport.size;
    let mut clip = match resolve_layer_clip(layer.clip, layer.transform, viewport) {
        Some(Some(clip)) => Some(clip),
        Some(None) => return None,
        None => None,
    };
    if let Some(resolved) = resolve_item_clip(item_clip, item_transform, viewport) {
        let item = resolved?;
        clip = match clip {
            Some(layer_clip) => Some(layer_clip.intersect(item)?),
            None => Some(item),
        };
    }
    Some(RenderPrimitiveState { blend, clip })
}
