//! Draw-state and clip resolution for primitive extraction.
//!
//! Sprite, mesh, and text extraction call these helpers to combine retained
//! item/layer blend and clip settings into backend-neutral primitive state. The
//! helpers stay pure and do not resolve texture readiness or emit vertices.

use crate::text::TextItem;
use crate::Transform2D;

use super::super::draw_state::{resolve_item_clip, resolve_layer_clip};
use super::super::mesh::{mesh_local_transform, Mesh};
use super::super::sprite::{sprite_local_transform, Sprite};
use super::super::{BlendMode, ItemClip, Layer, RenderPrimitiveState, Renderer};

pub(super) fn sprite_state(
    renderer: &Renderer,
    sprite: &Sprite,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    resolve_state(renderer, sprite.blend, sprite.clip, layer, || {
        layer.transform * sprite_local_transform(sprite)
    })
}

pub(super) fn mesh_state(
    renderer: &Renderer,
    mesh: &Mesh,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    resolve_state(renderer, mesh.blend, mesh.clip, layer, || {
        layer.transform * mesh_local_transform(mesh)
    })
}

pub(super) fn text_state(
    renderer: &Renderer,
    text: &TextItem,
    layer: &Layer,
) -> Option<RenderPrimitiveState> {
    resolve_state(renderer, text.blend, text.clip, layer, || {
        layer.transform * Transform2D::translation(text.position)
    })
}

fn resolve_state(
    renderer: &Renderer,
    blend: BlendMode,
    item_clip: Option<ItemClip>,
    layer: &Layer,
    item_transform: impl FnOnce() -> Transform2D,
) -> Option<RenderPrimitiveState> {
    let viewport = renderer.viewport.size;
    let mut clip = match resolve_layer_clip(layer.clip, layer.transform, viewport) {
        Some(Some(clip)) => Some(clip),
        Some(None) => return None,
        None => None,
    };
    // Only a clip needs the item's transform, and most items have none.
    if let Some(item_clip) = item_clip {
        let resolved = resolve_item_clip(Some(item_clip), item_transform(), viewport)?;
        let item = resolved?;
        clip = match clip {
            Some(layer_clip) => Some(layer_clip.intersect(item)?),
            None => Some(item),
        };
    }
    Some(RenderPrimitiveState { blend, clip })
}
