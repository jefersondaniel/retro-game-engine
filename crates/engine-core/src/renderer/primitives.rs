//! Backend-neutral render primitive data extracted from retained renderer state.
//!
//! Host renderers consume these values after the retained renderer resolves item
//! order, transforms, texture identities, blend state, and conservative clips.
//! The types remain pure engine-core data: backend-native texture, buffer,
//! framebuffer, and shader handles stay in host renderer crates.

use std::sync::Arc;

use glam::Vec2;

use crate::{Image, ImageData, ImageSnapshot};

use super::mesh::TextureWrap;
use super::{AtlasRegionRect, Color, ColorTransform, ItemId, RenderPrimitiveState};

#[derive(Debug, Clone)]
pub struct RenderSprite {
    pub item: ItemId,
    pub image: Image,
    pub image_data: ImageData,
    pub source_rect: AtlasRegionRect,
    pub position: Vec2,
    pub size: Vec2,
    pub color_mod: Color,
    pub color_transform: ColorTransform,
}

#[derive(Debug, Clone)]
pub struct RenderQuad {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub source_rect: AtlasRegionRect,
    pub positions: [Vec2; 4],
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub state: RenderPrimitiveState,
}

#[derive(Debug, Clone)]
pub struct RenderMesh {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub wrap: TextureWrap,
    pub vertices: Vec<RenderVertex>,
    pub indices: Vec<u32>,
    pub state: RenderPrimitiveState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderVertex {
    pub position: Vec2,
    pub uv: Vec2,
    pub color: Color,
    pub color_transform: ColorTransform,
}

#[derive(Debug, Clone)]
pub enum RenderPrimitive {
    Quad(RenderQuad),
    Mesh(RenderMesh),
}

#[derive(Debug, Clone)]
pub enum RenderTexture {
    Image {
        snapshot: ImageSnapshot,
        filter: TextureFilter,
    },
    PaletteVariant {
        snapshot: ImageSnapshot,
        revision: u64,
        filter: TextureFilter,
    },
    GlyphAtlas {
        page: GlyphAtlasTexture,
        filter: TextureFilter,
    },
    BitmapFontPage {
        page: BitmapFontPageTexture,
        filter: TextureFilter,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFilter {
    Nearest,
    Linear,
}

#[derive(Debug, Clone)]
pub struct GlyphAtlasTexture {
    pub id: u64,
    pub version: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

#[derive(Debug, Clone)]
pub struct BitmapFontPageTexture {
    pub font_id: u64,
    pub page_id: u32,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}
