//! Retained 2D renderer state and render extraction types.
//!
//! The framework renderer stores CPU-side mirrors for layers, sprites, atlases,
//! and future retained items. Host renderers consume extracted `RenderSprite`
//! data and keep backend-specific GPU state outside the core crate.

use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

use thunderdome::Index;

use glam::{vec2, UVec2, Vec2};

use crate::resources::{
    with_resources, with_resources_mut, AtlasRegionReadiness, FontState, ImageState, StoreHandle,
};
use crate::text::{
    prepare_text_glyphs, render_text_quads, CachedGlyph, GlyphAtlasPage, GlyphKey, TextInit,
    TextItem, TextMutation,
};
use crate::{Font, Image, ImageData, ImageSnapshot, Result, Transform2D, TtfFontData};
use indexed::{convert_palette_variant, PaletteVariantKey, PaletteVariantState};
use mesh::{mesh_transform, uv_in_unit_range, Mesh};

mod draw_state;
mod extract;
pub mod indexed;
mod mesh;
mod sprite;

pub use draw_state::{
    BlendMode, ClipRect, ItemClip, LayerClip, RenderClipRect, RenderPrimitiveState,
};
pub use indexed::{IndexedImage, IndexedImageData, MaskPolicy, Palette, PaletteVariant};
pub use mesh::{MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, TextureWrap};
use sprite::{sprite_quad_positions, Sprite};
pub use sprite::{SpriteInit, SpriteMutation, SpriteSource};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Atlas {
    index: Index,
}

impl Atlas {
    pub fn image(&self) -> Option<Image> {
        with_resources(|stores| stores.atlas(*self).map(|atlas| atlas.image))
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Atlas {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasRegionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl AtlasRegionRect {
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AtlasRegion {
    index: Index,
}

impl AtlasRegion {
    fn new(atlas: Atlas, rect: AtlasRegionRect) -> Self {
        let readiness = atlas_region_initial_readiness(atlas, rect);
        with_resources_mut(|stores| stores.insert_atlas_region(atlas, rect, readiness))
    }

    pub fn is_ready(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.atlas_region(*self).map(|region| &region.readiness),
                Some(AtlasRegionReadiness::Ready)
            )
        })
    }

    pub fn is_failed(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.atlas_region(*self).map(|region| &region.readiness),
                Some(AtlasRegionReadiness::Failed(_))
            )
        })
    }

    pub fn error(&self) -> Option<String> {
        with_resources(|stores| match stores.atlas_region(*self) {
            Some(region) => match &region.readiness {
                AtlasRegionReadiness::Failed(error) => Some(error.clone()),
                AtlasRegionReadiness::Pending | AtlasRegionReadiness::Ready => None,
            },
            None => None,
        })
    }

    pub fn rect(&self) -> AtlasRegionRect {
        with_resources(|stores| {
            stores
                .atlas_region(*self)
                .map(|region| region.rect)
                .unwrap_or(AtlasRegionRect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                })
        })
    }

    fn atlas(&self) -> Option<Atlas> {
        with_resources(|stores| stores.atlas_region(*self).map(|region| region.atlas))
    }

    fn source_image(&self) -> Option<Image> {
        self.atlas().and_then(|atlas| atlas.image())
    }

    fn validate_if_possible(&self) {
        validate_atlas_region_if_possible(*self);
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }
}

impl fmt::Debug for AtlasRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AtlasRegion")
            .field("rect", &self.rect())
            .field("is_ready", &self.is_ready())
            .field("is_failed", &self.is_failed())
            .finish()
    }
}

impl StoreHandle for AtlasRegion {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
    }
}

fn validate_atlas_rect(rect: AtlasRegionRect, dimensions: Option<(u32, u32)>) -> Result<()> {
    let Some((image_width, image_height)) = dimensions else {
        anyhow::bail!("atlas source image dimensions are unavailable");
    };
    let right = rect
        .x
        .checked_add(rect.width)
        .ok_or_else(|| anyhow::anyhow!("atlas region x + width overflows"))?;
    let bottom = rect
        .y
        .checked_add(rect.height)
        .ok_or_else(|| anyhow::anyhow!("atlas region y + height overflows"))?;
    if right > image_width || bottom > image_height {
        anyhow::bail!(
            "atlas region ({}, {}, {}, {}) exceeds source image bounds {}x{}",
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            image_width,
            image_height
        );
    }
    Ok(())
}

fn atlas_region_initial_readiness(atlas: Atlas, rect: AtlasRegionRect) -> AtlasRegionReadiness {
    let Some(image) = atlas.image() else {
        return AtlasRegionReadiness::Failed("atlas handle is stale".to_string());
    };
    if let Some(error) = image.error() {
        AtlasRegionReadiness::Failed(format!("atlas source image failed: {error}"))
    } else if image.is_ready() {
        match validate_atlas_rect(rect, image.dimensions()) {
            Ok(()) => AtlasRegionReadiness::Ready,
            Err(error) => AtlasRegionReadiness::Failed(error.to_string()),
        }
    } else {
        AtlasRegionReadiness::Pending
    }
}

fn validate_atlas_region_if_possible(region: AtlasRegion) {
    with_resources_mut(|stores| {
        let Some(state) = stores.atlas_region(region) else {
            return;
        };
        if !matches!(state.readiness, AtlasRegionReadiness::Pending) {
            return;
        }
        let rect = state.rect;
        let Some(image) = stores.atlas(state.atlas).map(|atlas| atlas.image) else {
            if let Some(state) = stores.atlas_region_mut(region) {
                state.readiness = AtlasRegionReadiness::Failed("atlas handle is stale".to_string());
            }
            return;
        };

        let next = match stores.image(image) {
            Some(ImageState::Failed(error)) => Some(AtlasRegionReadiness::Failed(format!(
                "atlas source image failed: {error}"
            ))),
            Some(ImageState::Ready(payload)) => Some(
                validate_atlas_rect(rect, Some(payload.data.dimensions()))
                    .map(|()| AtlasRegionReadiness::Ready)
                    .unwrap_or_else(|error| AtlasRegionReadiness::Failed(error.to_string())),
            ),
            Some(ImageState::Loading | ImageState::Installing(_)) => None,
            None => Some(AtlasRegionReadiness::Failed(
                "atlas source image handle is stale".to_string(),
            )),
        };
        if let Some(next) = next {
            if let Some(state) = stores.atlas_region_mut(region) {
                state.readiness = next;
            }
        }
    });
}

fn validate_sprite_source(source: &SpriteSource) -> Result<()> {
    match source {
        SpriteSource::Image(image) if !image.is_alive() => Err(StaleHandle {
            kind: HandleKind::Image,
            id: image.debug_id(),
        }
        .into()),
        SpriteSource::AtlasRegion(region)
            if with_resources(|stores| stores.atlas_region(*region).is_none()) =>
        {
            Err(StaleHandle {
                kind: HandleKind::AtlasRegion,
                id: region.debug_id(),
            }
            .into())
        }
        SpriteSource::PaletteVariant(variant) if !variant.is_alive() => Err(StaleHandle {
            kind: HandleKind::PaletteVariant,
            id: variant.debug_id(),
        }
        .into()),
        SpriteSource::Image(_) | SpriteSource::AtlasRegion(_) | SpriteSource::PaletteVariant(_) => {
            Ok(())
        }
    }
}

fn validate_mesh_source(
    source: MeshSource,
    geometry: &MeshGeometry,
    wrap: TextureWrap,
) -> Result<()> {
    match source {
        MeshSource::Image(image) if !image.is_alive() => Err(StaleHandle {
            kind: HandleKind::Image,
            id: image.debug_id(),
        }
        .into()),
        MeshSource::AtlasRegion(region)
            if with_resources(|stores| stores.atlas_region(region).is_none()) =>
        {
            Err(StaleHandle {
                kind: HandleKind::AtlasRegion,
                id: region.debug_id(),
            }
            .into())
        }
        MeshSource::PaletteVariant(variant) if !variant.is_alive() => Err(StaleHandle {
            kind: HandleKind::PaletteVariant,
            id: variant.debug_id(),
        }
        .into()),
        MeshSource::AtlasRegion(_) => {
            if wrap == TextureWrap::Repeat {
                anyhow::bail!("atlas-region mesh sources do not support repeat wrap");
            }
            if geometry
                .vertices()
                .iter()
                .any(|vertex| !uv_in_unit_range(vertex.uv))
            {
                anyhow::bail!("atlas-region mesh UVs must be within 0.0..=1.0");
            }
            Ok(())
        }
        MeshSource::Image(_) | MeshSource::PaletteVariant(_) => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerId(u64);

impl LayerId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(u64);

impl ItemId {
    pub fn raw(self) -> u64 {
        self.0
    }

    #[doc(hidden)]
    pub fn from_raw_for_tests(id: u64) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerConfig {
    pub priority: i32,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self { priority: 0 }
    }
}

#[derive(Debug, Clone)]
pub struct RenderSprite {
    pub item: ItemId,
    pub image: Image,
    pub image_data: ImageData,
    pub source_rect: AtlasRegionRect,
    pub position: Vec2,
    pub size: Vec2,
    pub color_mod: Color,
}

#[derive(Debug, Clone)]
pub struct RenderQuad {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub source_rect: AtlasRegionRect,
    pub positions: [Vec2; 4],
    pub color_mod: Color,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    pub extracted_quads: u32,
    pub batches: u32,
    pub draw_calls: u32,
    pub texture_uploads: u32,
    pub buffer_uploads: u32,
    pub uploaded_vertex_bytes: u32,
    pub path: RenderPath,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RenderPath {
    #[default]
    DynamicVertex,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceStatus {
    Loading,
    Installing,
    Ready,
    Failed,
    Stale,
}

#[derive(Debug, thiserror::Error)]
#[error("stale handle: {kind:?} #{id}")]
pub struct StaleHandle {
    pub kind: HandleKind,
    pub id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    Image,
    Sound,
    Font,
    GenericAsset,
    BinaryAsset,
    Atlas,
    AtlasRegion,
    IndexedImage,
    PaletteVariant,
    Layer,
    Item,
    AudioGroup,
}

#[derive(Debug)]
pub struct Renderer {
    viewport: ViewportConfig,
    backend_caps: RendererBackendCaps,
    clear_color: Color,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: HashMap<LayerId, Layer>,
    sprites: HashMap<ItemId, Sprite>,
    texts: HashMap<ItemId, TextItem>,
    meshes: HashMap<ItemId, Mesh>,
    glyph_cache: HashMap<GlyphKey, CachedGlyph>,
    glyph_pages: Vec<GlyphAtlasPage>,
    next_glyph_page_id: u64,
    render_order: Vec<OrderedItem>,
    render_order_dirty: bool,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Renderer {
    pub fn new(config: RendererConfig) -> Result<Self> {
        Ok(Self {
            viewport: config.viewport,
            backend_caps: config.backend_caps,
            clear_color: config.clear_color,
            next_layer_id: 1,
            next_item_id: 1,
            next_insertion_order: 1,
            layers: HashMap::new(),
            sprites: HashMap::new(),
            texts: HashMap::new(),
            meshes: HashMap::new(),
            glyph_cache: HashMap::new(),
            glyph_pages: Vec::new(),
            next_glyph_page_id: 1,
            render_order: Vec::new(),
            render_order_dirty: true,
            _not_send_sync: PhantomData,
        })
    }

    pub fn clear_color(&self) -> Color {
        self.clear_color
    }

    pub fn viewport(&self) -> ViewportConfig {
        self.viewport
    }

    pub fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
    }

    pub fn create_image(&mut self, data: ImageData) -> Result<Image> {
        Ok(Image::ready(data))
    }

    pub fn create_indexed_image(&mut self, data: IndexedImageData) -> Result<IndexedImage> {
        if data.width() > self.backend_caps.max_texture_size.x
            || data.height() > self.backend_caps.max_texture_size.y
        {
            anyhow::bail!(
                "indexed image dimensions {}x{} exceed backend max texture size {}x{}",
                data.width(),
                data.height(),
                self.backend_caps.max_texture_size.x,
                self.backend_caps.max_texture_size.y
            );
        }
        Ok(with_resources_mut(|stores| {
            stores.insert_indexed_image(data)
        }))
    }

    pub fn palette_variant(
        &mut self,
        source: IndexedImage,
        palette: Palette,
        policy: MaskPolicy,
    ) -> Result<PaletteVariant> {
        if !source.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::IndexedImage,
                id: source.debug_id(),
            }
            .into());
        }
        let key = PaletteVariantKey::new(source, palette, policy);
        if let Some(variant) = with_resources(|stores| stores.cached_palette_variant(&key)) {
            return Ok(variant);
        }
        let payload = with_resources(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| anyhow::anyhow!("indexed image handle is stale"))?;
            convert_palette_variant(indexed, key.palette(), key.policy(), 1)
        })?;
        let variant = with_resources_mut(|stores| {
            let state = PaletteVariantState {
                source,
                palette: key.palette().clone(),
                policy: key.policy(),
                cache_key: Some(key.clone()),
                payload: Some(payload),
            };
            let variant = stores.insert_palette_variant(state);
            stores.cache_palette_variant(key, variant);
            variant
        });
        Ok(variant)
    }

    pub fn update_palette_variant(
        &mut self,
        variant: PaletteVariant,
        palette: Palette,
    ) -> Result<()> {
        if !variant.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::PaletteVariant,
                id: variant.debug_id(),
            }
            .into());
        }
        let (source, policy, revision) = with_resources(|stores| {
            let state = stores
                .palette_variant(variant)
                .ok_or_else(|| anyhow::anyhow!("palette variant handle is stale"))?;
            let revision = state
                .payload
                .as_ref()
                .map(|payload| payload.revision + 1)
                .unwrap_or(1);
            Ok::<_, anyhow::Error>((state.source, state.policy, revision))
        })?;
        let payload = with_resources(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| anyhow::anyhow!("indexed image handle is stale"))?;
            convert_palette_variant(indexed, &palette, policy, revision)
        })?;
        with_resources_mut(|stores| {
            let old_key = stores
                .palette_variant(variant)
                .and_then(|state| state.cache_key.clone());
            if let Some(key) = old_key {
                stores.uncache_palette_variant(&key);
            }
            if let Some(state) = stores.palette_variant_mut(variant) {
                state.palette = palette;
                state.cache_key = None;
                state.payload = Some(payload);
            }
        });
        Ok(())
    }

    pub fn create_ttf_font(&mut self, data: TtfFontData) -> Result<Font> {
        Ok(Font::ready(data))
    }

    #[doc(hidden)]
    pub fn install_font(&mut self, font: &Font, data: TtfFontData) -> Result<()> {
        if !font.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into());
        }
        font.set_ready(data);
        Ok(())
    }

    pub fn create_atlas(&mut self, image: Image) -> Result<Atlas> {
        if !image.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into());
        }
        Ok(with_resources_mut(|stores| stores.insert_atlas(image)))
    }

    pub fn atlas_region(&mut self, atlas: &Atlas, rect: AtlasRegionRect) -> Result<AtlasRegion> {
        if with_resources(|stores| stores.atlas(*atlas).is_none()) {
            return Err(StaleHandle {
                kind: HandleKind::Atlas,
                id: atlas.debug_id(),
            }
            .into());
        }
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        if let Some(image) = atlas.image() {
            if image.is_ready() {
                validate_atlas_rect(rect, image.dimensions())?;
            }
        }

        let region = AtlasRegion::new(atlas.clone(), rect);
        Ok(region)
    }

    pub fn image_status(&self, image: Image) -> Result<ResourceStatus> {
        with_resources(|stores| match stores.image(image) {
            Some(ImageState::Loading) => Ok(ResourceStatus::Loading),
            Some(ImageState::Installing(_)) => Ok(ResourceStatus::Installing),
            Some(ImageState::Ready(_)) => Ok(ResourceStatus::Ready),
            Some(ImageState::Failed(_)) => Ok(ResourceStatus::Failed),
            None => Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into()),
        })
    }

    pub fn font_status(&self, font: Font) -> Result<ResourceStatus> {
        with_resources(|stores| match stores.font(font) {
            Some(FontState::Loading) => Ok(ResourceStatus::Loading),
            Some(FontState::Installing(_)) => Ok(ResourceStatus::Installing),
            Some(FontState::Ready(_)) => Ok(ResourceStatus::Ready),
            Some(FontState::Failed(_)) => Ok(ResourceStatus::Failed),
            None => Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into()),
        })
    }

    pub fn image_dimensions(&self, image: Image) -> Result<Option<(u32, u32)>> {
        if !image.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into());
        }
        Ok(image.dimensions())
    }

    pub fn unload_image(&mut self, image: Image) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_image(image)).is_some() {
            self.remove_items_using_image(image);
            self.remove_atlases_using_image(image);
        }
        Ok(())
    }

    pub fn unload_indexed_image(&mut self, image: IndexedImage) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_indexed_image(image)).is_some() {
            let variants =
                with_resources(|stores| stores.palette_variants_for_indexed_image(image));
            for variant in variants {
                self.destroy_palette_variant(variant)?;
            }
        }
        Ok(())
    }

    pub fn destroy_palette_variant(&mut self, variant: PaletteVariant) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_palette_variant(variant)).is_some() {
            let before = self.sprites.len();
            self.sprites.retain(|_, sprite| match sprite.source {
                SpriteSource::PaletteVariant(source) => source != variant,
                SpriteSource::Image(_) | SpriteSource::AtlasRegion(_) => true,
            });
            if self.sprites.len() != before {
                self.render_order_dirty = true;
            }
            let before = self.meshes.len();
            self.meshes.retain(|_, mesh| match mesh.source {
                MeshSource::PaletteVariant(source) => source != variant,
                MeshSource::Image(_) | MeshSource::AtlasRegion(_) => true,
            });
            if self.meshes.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    pub fn unload_font(&mut self, font: Font) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_font(font)).is_some() {
            let before = self.texts.len();
            self.texts.retain(|_, text| text.font != font);
            if self.texts.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    pub fn destroy_atlas(&mut self, atlas: Atlas) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_atlas(atlas)).is_some() {
            let regions = self.regions_for_atlas(atlas);
            for region in regions {
                self.destroy_atlas_region(region)?;
            }
        }
        Ok(())
    }

    pub fn destroy_atlas_region(&mut self, region: AtlasRegion) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_atlas_region(region)).is_some() {
            let before = self.sprites.len();
            self.sprites.retain(|_, sprite| match sprite.source {
                SpriteSource::AtlasRegion(source) => source != region,
                SpriteSource::Image(_) | SpriteSource::PaletteVariant(_) => true,
            });
            if self.sprites.len() != before {
                self.render_order_dirty = true;
            }
            let before = self.meshes.len();
            self.meshes.retain(|_, mesh| match mesh.source {
                MeshSource::AtlasRegion(source) => source != region,
                MeshSource::Image(_) | MeshSource::PaletteVariant(_) => true,
            });
            if self.meshes.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    pub fn create_layer(&mut self, config: LayerConfig) -> Result<LayerId> {
        let id = LayerId(self.next_layer_id);
        self.next_layer_id += 1;
        self.layers.insert(
            id,
            Layer {
                config,
                transform: Transform2D::identity(),
                clip: None,
            },
        );
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn set_layer_transform(&mut self, layer: LayerId, transform: Transform2D) -> Result<()> {
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        layer_state.transform = transform;
        Ok(())
    }

    pub fn set_layer_clip(&mut self, layer: LayerId, clip: LayerClip) -> Result<()> {
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        layer_state.clip = Some(clip);
        Ok(())
    }

    pub fn clear_layer_clip(&mut self, layer: LayerId) -> Result<()> {
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        layer_state.clip = None;
        Ok(())
    }

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if self.layers.remove(&layer).is_some() {
            self.sprites.retain(|_, sprite| sprite.layer != layer);
            self.texts.retain(|_, text| text.layer != layer);
            self.meshes.retain(|_, mesh| mesh.layer != layer);
            self.render_order_dirty = true;
        }
        Ok(())
    }

    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> Result<ItemId> {
        if !self.layers.contains_key(&init.layer) {
            return Err(StaleHandle {
                kind: HandleKind::Layer,
                id: init.layer.raw(),
            }
            .into());
        }
        validate_sprite_source(&source)?;

        let id = ItemId(self.next_item_id);
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        self.sprites
            .insert(id, Sprite::from_init(source, init, insertion_order));
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> Result<()> {
        let sprite = self.sprites.get_mut(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;

        if let Some(source) = mutation.source {
            validate_sprite_source(&source)?;
            sprite.source = source;
        }
        if let Some(z) = mutation.z {
            sprite.z = z;
            self.render_order_dirty = true;
        }
        if let Some(position) = mutation.position {
            sprite.position = position;
        }
        if let Some(scale) = mutation.scale {
            sprite.scale = scale;
        }
        if let Some(rotation) = mutation.rotation {
            sprite.rotation = rotation;
        }
        if let Some(origin) = mutation.origin {
            sprite.origin = origin;
        }
        if let Some(flip_h) = mutation.flip_h {
            sprite.flip_h = flip_h;
        }
        if let Some(flip_v) = mutation.flip_v {
            sprite.flip_v = flip_v;
        }
        if let Some(color_mod) = mutation.color_mod {
            sprite.color_mod = color_mod;
        }
        if let Some(blend) = mutation.blend {
            sprite.blend = blend;
        }
        if let Some(clip) = mutation.clip {
            sprite.clip = clip;
        }
        Ok(())
    }

    pub fn create_mesh(&mut self, init: MeshInit) -> Result<ItemId> {
        if !self.layers.contains_key(&init.layer) {
            return Err(StaleHandle {
                kind: HandleKind::Layer,
                id: init.layer.raw(),
            }
            .into());
        }
        validate_mesh_source(init.source, &init.geometry, init.wrap)?;

        let id = ItemId(self.next_item_id);
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        self.meshes
            .insert(id, Mesh::from_init(init, insertion_order));
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn update_mesh(&mut self, item: ItemId, mutation: MeshMutation) -> Result<()> {
        let mesh = self.meshes.get_mut(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;

        let next_source = mutation.source.unwrap_or(mesh.source);
        let next_wrap = mutation.wrap.unwrap_or(mesh.wrap);
        let next_geometry = mutation.geometry.as_ref().unwrap_or(&mesh.geometry);
        validate_mesh_source(next_source, next_geometry, next_wrap)?;

        if let Some(source) = mutation.source {
            mesh.source = source;
        }
        if let Some(geometry) = mutation.geometry {
            mesh.geometry = geometry;
        }
        if let Some(wrap) = mutation.wrap {
            mesh.wrap = wrap;
        }
        if let Some(z) = mutation.z {
            mesh.z = z;
            self.render_order_dirty = true;
        }
        if let Some(position) = mutation.position {
            mesh.position = position;
        }
        if let Some(scale) = mutation.scale {
            mesh.scale = scale;
        }
        if let Some(rotation) = mutation.rotation {
            mesh.rotation = rotation;
        }
        if let Some(origin) = mutation.origin {
            mesh.origin = origin;
        }
        if let Some(color_mod) = mutation.color_mod {
            mesh.color_mod = color_mod;
        }
        if let Some(blend) = mutation.blend {
            mesh.blend = blend;
        }
        if let Some(clip) = mutation.clip {
            mesh.clip = clip;
        }
        Ok(())
    }

    pub fn create_text(&mut self, init: TextInit) -> Result<ItemId> {
        if init.font_size == 0 {
            anyhow::bail!("text font size must be non-zero");
        }
        if !self.layers.contains_key(&init.layer) {
            return Err(StaleHandle {
                kind: HandleKind::Layer,
                id: init.layer.raw(),
            }
            .into());
        }
        if !init.font.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Font,
                id: init.font.debug_id(),
            }
            .into());
        }

        let id = ItemId(self.next_item_id);
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        self.texts
            .insert(id, TextItem::from_init(init, insertion_order));
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn update_text(&mut self, item: ItemId, mutation: TextMutation) -> Result<()> {
        let text = self.texts.get_mut(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;

        if let Some(value) = mutation.text {
            text.text = value;
        }
        if let Some(font) = mutation.font {
            if !font.is_alive() {
                return Err(StaleHandle {
                    kind: HandleKind::Font,
                    id: font.debug_id(),
                }
                .into());
            }
            text.font = font;
        }
        if let Some(font_size) = mutation.font_size {
            if font_size == 0 {
                anyhow::bail!("text font size must be non-zero");
            }
            text.font_size = font_size;
        }
        if let Some(z) = mutation.z {
            text.z = z;
            self.render_order_dirty = true;
        }
        if let Some(position) = mutation.position {
            text.position = position;
        }
        if let Some(color) = mutation.color {
            text.color = color;
        }
        if let Some(options) = mutation.options {
            text.options = options;
        }
        if let Some(blend) = mutation.blend {
            text.blend = blend;
        }
        if let Some(clip) = mutation.clip {
            text.clip = clip;
        }
        Ok(())
    }

    pub fn destroy_item(&mut self, item: ItemId) -> Result<()> {
        let removed = self.sprites.remove(&item).is_some()
            || self.texts.remove(&item).is_some()
            || self.meshes.remove(&item).is_some();
        if removed {
            self.render_order_dirty = true;
        }
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<()> {
        for sprite in self.sprites.values() {
            match &sprite.source {
                SpriteSource::Image(image) => image.finish_installing(),
                SpriteSource::AtlasRegion(region) => {
                    if let Some(image) = region.source_image() {
                        image.finish_installing();
                        region.validate_if_possible();
                    }
                }
                SpriteSource::PaletteVariant(_) => {}
            }
        }
        for mesh in self.meshes.values() {
            match mesh.source {
                MeshSource::Image(image) => image.finish_installing(),
                MeshSource::AtlasRegion(region) => {
                    if let Some(image) = region.source_image() {
                        image.finish_installing();
                        region.validate_if_possible();
                    }
                }
                MeshSource::PaletteVariant(_) => {}
            }
        }
        for text in self.texts.values() {
            if let Some(data) = text.font.take_installing() {
                text.font.set_ready(data);
            }
        }
        for region in with_resources(|stores| stores.atlas_region_handles()) {
            if let Some(image) = region.source_image() {
                image.finish_installing();
            }
            region.validate_if_possible();
        }
        Ok(())
    }

    pub fn rebuild_gpu_state_from_cpu_mirrors(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn render(&mut self) -> Result<()> {
        Ok(())
    }

    #[doc(hidden)]
    pub fn render_sprites(&self) -> Vec<RenderSprite> {
        let mut sprites = self
            .sprites
            .iter()
            .filter_map(|(item, sprite)| {
                let layer = self.layers.get(&sprite.layer)?;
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

    #[doc(hidden)]
    pub fn render_quads(&mut self) -> Vec<RenderQuad> {
        let mut quads = Vec::new();
        self.render_quads_into(&mut quads);
        quads
    }

    #[doc(hidden)]
    pub fn render_quads_into(&mut self, quads: &mut Vec<RenderQuad>) {
        let mut primitives = Vec::new();
        self.render_primitives_into(&mut primitives);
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

    #[doc(hidden)]
    pub fn render_primitives(&mut self) -> Vec<RenderPrimitive> {
        let mut primitives = Vec::new();
        self.render_primitives_into(&mut primitives);
        primitives
    }

    #[doc(hidden)]
    pub fn render_primitives_into(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        primitives.clear();
        self.rebuild_render_order_if_dirty();
        self.prepare_text_for_rendering();

        for index in 0..self.render_order.len() {
            let ordered = self.render_order[index];
            match ordered.kind {
                OrderedItemKind::Sprite(item) => {
                    if let Some(quad) = self.extract_sprite_quad(item) {
                        primitives.push(RenderPrimitive::Quad(quad));
                    }
                }
                OrderedItemKind::Text(item) => {
                    let Some(text) = self.texts.get(&item).cloned() else {
                        continue;
                    };
                    let Some(layer) = self.layers.get(&text.layer) else {
                        continue;
                    };
                    let mut quads = Vec::new();
                    self.render_text_quads_into(item, &text, layer.transform, &mut quads);
                    primitives.extend(quads.into_iter().map(RenderPrimitive::Quad));
                }
                OrderedItemKind::Mesh(item) => {
                    if let Some(mesh) = self.extract_mesh(item) {
                        primitives.push(RenderPrimitive::Mesh(mesh));
                    }
                }
            }
        }
    }

    fn prepare_text_for_rendering(&mut self) {
        for ordered in &self.render_order {
            let OrderedItemKind::Text(item) = ordered.kind else {
                continue;
            };
            let Some(text) = self.texts.get(&item) else {
                continue;
            };
            let Some(layer) = self.layers.get(&text.layer) else {
                continue;
            };
            if extract::text_state(self, text, layer)
                .map(|state| state.clip)
                .is_none()
            {
                continue;
            }
            prepare_text_glyphs(
                text,
                &mut self.glyph_cache,
                &mut self.glyph_pages,
                &mut self.next_glyph_page_id,
            );
        }
        for page in &mut self.glyph_pages {
            page.finish_snapshot();
        }
    }

    fn extract_sprite_quad(&self, item: ItemId) -> Option<RenderQuad> {
        let sprite = self.sprites.get(&item)?;
        let layer = self.layers.get(&sprite.layer)?;
        let (snapshot, source_rect) = render_source_snapshot(&sprite.source)?;
        let layer_transform = layer.transform;
        let state = extract::sprite_state(self, sprite, layer)?;
        Some(RenderQuad {
            item,
            texture: render_texture(&sprite.source, snapshot),
            source_rect,
            positions: sprite_quad_positions(sprite, source_rect, layer_transform),
            color_mod: sprite.color_mod,
            state,
        })
    }

    fn extract_mesh(&self, item: ItemId) -> Option<RenderMesh> {
        let mesh = self.meshes.get(&item)?;
        let layer = self.layers.get(&mesh.layer)?;
        let layer_transform = layer.transform;
        let state = extract::mesh_state(self, mesh, layer)?;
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

    fn render_text_quads_into(
        &mut self,
        item: ItemId,
        text: &TextItem,
        transform: Transform2D,
        quads: &mut Vec<RenderQuad>,
    ) {
        let Some(layer) = self.layers.get(&text.layer) else {
            return;
        };
        let Some(state) = extract::text_state(self, text, layer) else {
            return;
        };
        render_text_quads(
            item,
            text,
            &mut self.glyph_cache,
            &mut self.glyph_pages,
            &mut self.next_glyph_page_id,
            transform,
            state,
            quads,
        )
    }

    fn rebuild_render_order_if_dirty(&mut self) {
        if !self.render_order_dirty {
            return;
        }
        self.render_order.clear();
        self.render_order
            .extend(self.sprites.iter().filter_map(|(item, sprite)| {
                let layer = self.layers.get(&sprite.layer)?;
                Some(OrderedItem {
                    priority: layer.config.priority,
                    z: sprite.z,
                    insertion_order: sprite.insertion_order,
                    kind: OrderedItemKind::Sprite(*item),
                })
            }));
        self.render_order
            .extend(self.texts.iter().filter_map(|(item, text)| {
                let layer = self.layers.get(&text.layer)?;
                Some(OrderedItem {
                    priority: layer.config.priority,
                    z: text.z,
                    insertion_order: text.insertion_order,
                    kind: OrderedItemKind::Text(*item),
                })
            }));
        self.render_order
            .extend(self.meshes.iter().filter_map(|(item, mesh)| {
                let layer = self.layers.get(&mesh.layer)?;
                Some(OrderedItem {
                    priority: layer.config.priority,
                    z: mesh.z,
                    insertion_order: mesh.insertion_order,
                    kind: OrderedItemKind::Mesh(*item),
                })
            }));
        self.render_order
            .sort_by_key(|item| (item.priority, item.z, item.insertion_order));
        self.render_order_dirty = false;
    }

    fn remove_items_using_image(&mut self, image: Image) {
        let before = self.sprites.len();
        self.sprites.retain(|_, sprite| match sprite.source {
            SpriteSource::Image(source) => source != image,
            SpriteSource::AtlasRegion(region) => region.source_image() != Some(image),
            SpriteSource::PaletteVariant(_) => true,
        });
        let before_meshes = self.meshes.len();
        self.meshes.retain(|_, mesh| match mesh.source {
            MeshSource::Image(source) => source != image,
            MeshSource::AtlasRegion(region) => region.source_image() != Some(image),
            MeshSource::PaletteVariant(_) => true,
        });
        if self.sprites.len() != before || self.meshes.len() != before_meshes {
            self.render_order_dirty = true;
        }
    }

    fn remove_atlases_using_image(&mut self, image: Image) {
        let atlases = with_resources(|stores| {
            stores
                .atlas_handles()
                .into_iter()
                .filter(|atlas| stores.atlas(*atlas).map(|state| state.image) == Some(image))
                .collect::<Vec<_>>()
        });
        for atlas in atlases {
            let _ = self.destroy_atlas(atlas);
        }
    }

    fn regions_for_atlas(&self, atlas: Atlas) -> Vec<AtlasRegion> {
        with_resources(|stores| stores.atlas_regions_for_atlas(atlas))
    }
}

#[derive(Debug, Clone, Copy)]
struct OrderedItem {
    priority: i32,
    z: i32,
    insertion_order: u64,
    kind: OrderedItemKind,
}

#[derive(Debug, Clone, Copy)]
enum OrderedItemKind {
    Sprite(ItemId),
    Text(ItemId),
    Mesh(ItemId),
}

fn render_source(source: &SpriteSource) -> Option<(Image, ImageData, AtlasRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let image_data = image.ready_data()?;
            let (width, height) = image_data.dimensions();
            let source_rect = AtlasRegionRect::new(0, 0, width, height).ok()?;
            Some((image.clone(), image_data, source_rect))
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
            let snapshot = image.ready_snapshot()?;
            let source_rect = AtlasRegionRect::new(0, 0, snapshot.width, snapshot.height).ok()?;
            Some((snapshot, source_rect))
        }
        SpriteSource::AtlasRegion(region) => {
            region.validate_if_possible();
            if !region.is_ready() {
                return None;
            }
            let snapshot = region.source_image()?.ready_snapshot()?;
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
            let snapshot = image.ready_snapshot()?;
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
            let snapshot = region.source_image()?.ready_snapshot()?;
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

#[derive(Debug, Clone)]
struct Layer {
    config: LayerConfig,
    transform: Transform2D,
    clip: Option<LayerClip>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RendererConfig {
    pub viewport: ViewportConfig,
    pub clear_color: Color,
    pub backend_caps: RendererBackendCaps,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            viewport: ViewportConfig::default(),
            clear_color: Color::rgb(0.05, 0.06, 0.08),
            backend_caps: RendererBackendCaps::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererBackendCaps {
    pub max_texture_size: UVec2,
}

impl Default for RendererBackendCaps {
    fn default() -> Self {
        Self {
            max_texture_size: UVec2::splat(4096),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportConfig {
    pub size: UVec2,
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self {
            size: UVec2::new(640, 480),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    pub fn modulate(self, other: Self) -> Self {
        Self::rgba(
            self.r * other.r,
            self.g * other.g,
            self.b * other.b,
            self.a * other.a,
        )
    }
}
