//! Retained renderer extraction modules.
//!
//! This module converts retained sprites, text, and meshes into ordered
//! backend-neutral primitives, and keeps draw-state/clip resolution close to the
//! extraction paths that use it. Resource mutation, item lifecycle, install, and
//! viewport APIs stay in their focused renderer modules.

mod cull;
mod prewarm;
mod primitives;
mod source_textures;
mod state;

pub(super) use cull::{layer_cull_area, layer_view, Cull, CullArea, CullingSink};
pub(super) use source_textures::SourceTextures;

pub(super) use prewarm::{
    append_prewarm_primitives, mesh_prewarm, prewarm_key, upload_key, MeshPrewarm,
};
pub(super) use primitives::{
    extract_item, extraction_transform, prepare_text_for_rendering, render_primitives_for_context,
    render_primitives_into_for_context, render_quads_into, render_sprites, FlatExtraction,
    LayerSpace,
};
