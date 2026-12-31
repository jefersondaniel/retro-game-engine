//! Backend-neutral render primitive data extracted from retained renderer state.
//!
//! Host renderers consume these values after the retained renderer resolves item
//! order, transforms, texture identities, blend state, and conservative clips.
//! The types remain pure engine-core data: backend-native texture, buffer,
//! framebuffer, and shader handles stay in host renderer crates.

use std::sync::Arc;

use glam::Vec2;

use crate::{AlphaMode, Image, ImageData, ImageSnapshot, TexturePixels};

use super::mesh::{MeshGeometry, MeshVertex, MeshWrap};
use super::texture_changes::TextureChanges;
use super::{Color, ColorTransform, ItemId, RenderPrimitiveState, SpriteRegionRect};
use crate::Transform2D;

#[derive(Debug, Clone)]
pub struct RenderSprite {
    pub item: ItemId,
    pub image: Image,
    pub image_data: ImageData,
    pub source_rect: SpriteRegionRect,
    pub position: Vec2,
    pub size: Vec2,
    pub color_mod: Color,
    pub color_transform: ColorTransform,
}

#[derive(Debug, Clone)]
pub struct RenderQuad {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub source_rect: SpriteRegionRect,
    pub positions: [Vec2; 4],
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub state: RenderPrimitiveState,
}

#[derive(Debug, Clone)]
pub struct RenderMesh {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub wrap: MeshWrap,
    /// The item's retained local geometry, shared with it rather than copied
    /// each frame. Hosts expand it with `vertices()` while writing their
    /// vertex buffers, so extracting a mesh allocates nothing.
    pub geometry: MeshGeometry,
    /// Maps local vertex positions to logical screen space.
    pub transform: Transform2D,
    /// The texture rectangle the geometry's UVs map onto.
    pub uv_rect: UvRect,
    /// The part of the texture one repeat of a repeating mesh covers, which
    /// its UVs wrap within along the axes that repeat and clamp to along the
    /// others: the whole texture, or the image inside a copy bordered with
    /// its opposite edges along the axes that repeat and its own edges along
    /// the others, so linear filtering blends across a repeat and not across
    /// a clamped edge (ADR 0062).
    pub repeat_rect: UvRect,
    /// Multiplies every vertex color.
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub state: RenderPrimitiveState,
}

impl RenderMesh {
    /// A mesh drawing `geometry` as is: identity transform, the whole
    /// texture, white modulation, no color effect, clamped, default state.
    pub fn new(item: ItemId, texture: RenderTexture, geometry: MeshGeometry) -> Self {
        Self {
            item,
            texture,
            wrap: MeshWrap::CLAMP_TO_EDGE,
            geometry,
            transform: Transform2D::identity(),
            uv_rect: UvRect::WHOLE,
            repeat_rect: UvRect::WHOLE,
            color_mod: Color::WHITE,
            color_transform: ColorTransform::identity(),
            state: RenderPrimitiveState::default(),
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.geometry.vertices().len()
    }

    pub fn indices(&self) -> &[u32] {
        self.geometry.indices()
    }

    /// Vertex `index` in screen space, with its texture coordinate and
    /// modulated color. Panics if `index` is out of range.
    pub fn vertex(&self, index: usize) -> RenderVertex {
        self.expand(&self.geometry.vertices()[index])
    }

    pub fn vertices(&self) -> impl ExactSizeIterator<Item = RenderVertex> + '_ {
        self.geometry
            .vertices()
            .iter()
            .map(|vertex| self.expand(vertex))
    }

    fn expand(&self, vertex: &MeshVertex) -> RenderVertex {
        RenderVertex {
            position: self.transform.transform_point(vertex.position),
            uv: self.uv_rect.map(vertex.uv),
            color: vertex.color.modulate(self.color_mod),
            color_transform: self.color_transform,
            w: vertex.w,
        }
    }
}

/// A rectangle in normalized texture coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl UvRect {
    pub const WHOLE: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// Map a 0..1 coordinate inside the rectangle; values outside 0..1 land
    /// outside it, which wrapping meshes rely on.
    pub fn map(self, uv: Vec2) -> Vec2 {
        Vec2::new(self.x + uv.x * self.width, self.y + uv.y * self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderVertex {
    pub position: Vec2,
    pub uv: Vec2,
    pub color: Color,
    pub color_transform: ColorTransform,
    /// The mesh vertex's homogeneous weight, which backends hand the GPU as
    /// clip-space `w`.
    pub w: f32,
}

#[derive(Debug, Clone)]
pub enum RenderPrimitive {
    Quad(RenderQuad),
    Mesh(RenderMesh),
}

/// A quad as extraction hands it on: what a `RenderQuad` holds, with its
/// texture borrowed. Extraction keeps the texture of a run's last source,
/// so sprites drawing from one atlas page, image or font page share it
/// rather than each cloning its pixel and change handles.
#[derive(Debug, Clone, Copy)]
pub struct QuadDraw<'a> {
    pub item: ItemId,
    pub texture: &'a RenderTexture,
    pub source_rect: SpriteRegionRect,
    pub positions: [Vec2; 4],
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub state: RenderPrimitiveState,
}

impl QuadDraw<'_> {
    /// The same quad, owning a clone of its texture.
    pub fn to_render_quad(&self) -> RenderQuad {
        RenderQuad {
            item: self.item,
            texture: self.texture.clone(),
            source_rect: self.source_rect,
            positions: self.positions,
            color_mod: self.color_mod,
            color_transform: self.color_transform,
            state: self.state,
        }
    }
}

impl<'a> From<&'a RenderQuad> for QuadDraw<'a> {
    fn from(quad: &'a RenderQuad) -> Self {
        Self {
            item: quad.item,
            texture: &quad.texture,
            source_rect: quad.source_rect,
            positions: quad.positions,
            color_mod: quad.color_mod,
            color_transform: quad.color_transform,
            state: quad.state,
        }
    }
}

/// Where extraction puts what it draws, in draw order: a list of
/// primitives, or a host's batcher writing vertices as they come
/// (`engine_gl::LayerRunCache`), which needs no primitive in between.
pub trait PrimitiveSink {
    fn quad(&mut self, quad: &QuadDraw<'_>);

    /// Anything other than a quad with a borrowed texture: a mesh, or a
    /// quad that owns its texture already.
    fn primitive(&mut self, primitive: RenderPrimitive);
}

impl PrimitiveSink for Vec<RenderPrimitive> {
    fn quad(&mut self, quad: &QuadDraw<'_>) {
        self.push(RenderPrimitive::Quad(quad.to_render_quad()));
    }

    fn primitive(&mut self, primitive: RenderPrimitive) {
        self.push(primitive);
    }
}

#[derive(Debug, Clone)]
pub enum RenderTexture {
    Image {
        snapshot: ImageSnapshot,
        filter: TextureFilter,
        /// Whether the texels are straight or premultiplied (ADR 0062): the
        /// shader multiplies straight colors by their alpha, and draws
        /// premultiplied ones as they are.
        alpha: AlphaMode,
    },
    /// A palette variant: an 8-bit index texture drawn through one row of a
    /// palette page (ADR 0030). Always sampled with nearest filtering, since
    /// interpolated indices are meaningless.
    Indexed {
        indices: IndexTextureSnapshot,
        palette: PalettePageTexture,
        palette_row: u32,
    },
    GlyphAtlas {
        page: GlyphAtlasTexture,
        filter: TextureFilter,
    },
    BitmapFontPage {
        page: BitmapFontPageTexture,
        filter: TextureFilter,
        /// The page's `AlphaMode`, as for `Image`.
        alpha: AlphaMode,
    },
}

impl RenderTexture {
    /// Whether the texture's colors are already multiplied by their alpha.
    /// Index textures look up straight palette colors, and glyph atlases
    /// hold straight coverage.
    pub fn alpha_mode(&self) -> AlphaMode {
        match self {
            Self::Image { alpha, .. } | Self::BitmapFontPage { alpha, .. } => *alpha,
            Self::Indexed { .. } | Self::GlyphAtlas { .. } => AlphaMode::Straight,
        }
    }
}

/// Width and height of a palette page texture: 256 palettes of 256 RGBA8
/// colors.
pub const PALETTE_PAGE_SIZE: u32 = 256;

/// Pixels of an indexed image or an atlas's index page, one byte per texel, for
/// upload as an index texture. `revision` changes when an atlas page gains
/// an image; a texture of one image keeps revision 0.
#[derive(Debug, Clone)]
pub struct IndexTextureSnapshot {
    pub id: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    /// Read them only to upload or copy them (`TexturePixels::read`).
    pub indices: TexturePixels,
    /// The rectangles written since earlier revisions, so hosts can upload
    /// only those (ADR 0045); empty for textures that never change.
    pub changes: TextureChanges,
}

/// A `PALETTE_PAGE_SIZE` square RGBA8 texture whose rows are palettes.
#[derive(Debug, Clone)]
pub struct PalettePageTexture {
    pub id: u64,
    pub revision: u64,
    pub pixels: Arc<[u8]>,
    /// The rectangles written since earlier revisions, so hosts can upload
    /// only those (ADR 0045); empty for textures that never change.
    pub changes: TextureChanges,
    /// The rows whose every color is opaque or draws nothing.
    pub solid_rows: SolidPaletteRows,
}

/// Which rows of a palette page are solid: each of their colors is opaque, or
/// has zero in every channel. Such a color is its own product with its alpha,
/// so a GPU host needn't multiply it (ADR 0109).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SolidPaletteRows([u64; 4]);

impl SolidPaletteRows {
    pub fn contains(&self, row: u32) -> bool {
        self.0
            .get(row as usize / 64)
            .is_some_and(|word| word & (1 << (row % 64)) != 0)
    }

    pub(crate) fn set(&mut self, row: u32, solid: bool) {
        let word = &mut self.0[row as usize / 64];
        let bit = 1 << (row % 64);
        *word = if solid { *word | bit } else { *word & !bit };
    }
}

impl PalettePageTexture {
    /// The texture coordinate of the center of `row`, which every vertex of
    /// a draw with that row carries.
    pub fn row_coordinate(row: u32) -> f32 {
        (row as f32 + 0.5) / PALETTE_PAGE_SIZE as f32
    }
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
    /// The rectangles written since earlier revisions, so hosts can upload
    /// only those (ADR 0045); empty for textures that never change.
    pub changes: TextureChanges,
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
