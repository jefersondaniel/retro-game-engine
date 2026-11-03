//! Retained 2D renderer state and game-facing renderer APIs.
//!
//! The framework renderer stores CPU-side mirrors for layers, sprites, text,
//! meshes, atlases, and image/font resources. Host renderers consume extracted
//! backend-neutral primitives through focused extraction modules; backend-specific
//! GPU objects stay outside the core crate.

use std::collections::HashMap;

use glam::UVec2;

use crate::resources::{foreign_handle_error, OwnedId, ResourceOwner};
use crate::text::{TextItem, TtfGlyphCache};
use crate::{Image, Result, Transform2D};
use mesh::Mesh;

mod atlas;
pub(crate) mod atlas_pages;
mod color;
mod draw_state;
mod extract;
pub mod indexed;
mod install;
mod items;
mod layer_runs;
mod mesh;
pub(crate) mod output_scale;
mod palette_rows;
mod pending_work;
mod primitives;
mod resources;
mod sprite;
mod sprite_sheet;
mod stats;
mod text_metrics;
mod texture_budget;
mod texture_changes;
pub(crate) mod texture_id;
mod tiles;
mod viewport;

pub use atlas::Atlas;
pub use color::{Color, ColorTransform, GrayscaleWeights, LayerColor};
pub use draw_state::{
    BlendMode, ClipRect, ItemClip, LayerClip, RenderClipRect, RenderPrimitiveState,
};
pub use indexed::{IndexedImage, IndexedImageData, MaskPolicy, Palette, PaletteVariant};
pub use layer_runs::{RenderRun, RunExtraction, RunKey, RunStamp};
pub use mesh::{MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, TextureWrap};
pub use output_scale::RendererOutputContext;
pub use primitives::{
    BitmapFontPageTexture, GlyphAtlasTexture, IndexTextureSnapshot, PalettePageTexture, RenderMesh,
    RenderPrimitive, RenderQuad, RenderSprite, RenderTexture, RenderVertex, TextureFilter, UvRect,
    PALETTE_PAGE_SIZE,
};
use sprite::Sprite;
pub use sprite::{SpriteInit, SpriteMutation, SpriteSource};
pub use sprite_sheet::{SpriteRegion, SpriteRegionRect, SpriteSheet};
pub use stats::{ImageInstallStats, RenderPrimitiveStats, RenderStats};
pub use texture_budget::TextureBudget;
pub use texture_changes::TextureChanges;
pub use viewport::{
    project_logical_clip_to_physical_scissor, project_presentation_pointer, InvalidLogicalViewport,
    PhysicalScissorRect, PointerProjectionInput, PresentFilter, PresentationRect, Projection,
    ProjectionFit, RenderResolution, ScissorProjectionInput, ViewportConfig,
};

fn validate_sprite_source(renderer: &Renderer, source: &SpriteSource) -> Result<()> {
    match source {
        SpriteSource::Image(image) => renderer.ensure_image_live(*image),
        SpriteSource::SpriteRegion(region) => renderer.ensure_region_live(*region),
        SpriteSource::PaletteVariant(variant) => renderer.ensure_variant_live(*variant),
    }
}

fn validate_mesh_source(
    renderer: &Renderer,
    source: MeshSource,
    geometry: &MeshGeometry,
    wrap: TextureWrap,
) -> Result<()> {
    match source {
        MeshSource::SpriteRegion(region) => {
            renderer.ensure_region_live(region)?;
            if wrap == TextureWrap::Repeat {
                anyhow::bail!("sprite-region mesh sources do not support repeat wrap");
            }
            if !geometry.uvs_in_unit_range() {
                anyhow::bail!("sprite-region mesh UVs must be within 0.0..=1.0");
            }
            Ok(())
        }
        MeshSource::Image(image) => renderer.ensure_image_live(image),
        MeshSource::PaletteVariant(variant) => renderer.ensure_variant_live(variant),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerId(OwnedId);

impl LayerId {
    pub fn raw(self) -> u64 {
        self.0.id()
    }

    fn owner(self) -> crate::resources::ResourceOwnerId {
        self.0.owner()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(OwnedId);

impl ItemId {
    pub fn raw(self) -> u64 {
        self.0.id()
    }

    fn owner(self) -> crate::resources::ResourceOwnerId {
        self.0.owner()
    }

    #[doc(hidden)]
    pub fn from_raw_for_tests(id: u64) -> Self {
        // This testing escape hatch cannot name a live runtime owner. Give it a
        // fresh owner so every facade correctly treats it as foreign/stale.
        let owner = ResourceOwner::new().expect("test owner ID");
        Self(OwnedId::new(owner.id(), id))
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
    SpriteSheet,
    SpriteRegion,
    Atlas,
    IndexedImage,
    PaletteVariant,
    Layer,
    Item,
    AudioGroup,
}

#[derive(Debug)]
pub struct Renderer {
    owner: ResourceOwner,
    viewport: ViewportConfig,
    render_resolution: RenderResolution,
    present_filter: PresentFilter,
    texture_budget: TextureBudget,
    backend_caps: RendererBackendCaps,
    clear_color: Color,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: HashMap<LayerId, Layer>,
    sprites: HashMap<ItemId, Sprite>,
    texts: HashMap<ItemId, TextItem>,
    meshes: HashMap<ItemId, Mesh>,
    ttf_glyph_cache: TtfGlyphCache,
    palette_rows: palette_rows::PaletteRows,
    tiles: tiles::TileCache,
    /// Texture ids freed since hosts last took them: unloaded images, freed
    /// atlas pages, and their tiles. Hosts delete those GPU textures at once
    /// instead of waiting for the resident budget to evict them.
    released_textures: Vec<u64>,
    image_install_stats: ImageInstallStats,
    render_order: Vec<OrderedItem>,
    render_order_dirty: bool,
    /// Prewarm requests and what the last render left undone
    /// (`pending_work.rs`).
    pending: pending_work::PendingWork,
    /// Runs of the draw order and the revisions that say when hosts must
    /// extract them again (`layer_runs.rs`).
    runs: layer_runs::RunState,
}

impl Renderer {
    pub(crate) fn from_owner(owner: ResourceOwner, config: RendererConfig) -> Result<Self> {
        viewport::validate_logical_viewport(
            config.viewport,
            config.backend_caps.max_logical_viewport_size,
        )?;
        Ok(Self {
            owner,
            viewport: config.viewport,
            render_resolution: RenderResolution::Output,
            present_filter: PresentFilter::Nearest,
            texture_budget: TextureBudget::default(),
            backend_caps: config.backend_caps,
            clear_color: config.clear_color,
            next_layer_id: 1,
            next_item_id: 1,
            next_insertion_order: 1,
            layers: HashMap::new(),
            sprites: HashMap::new(),
            texts: HashMap::new(),
            meshes: HashMap::new(),
            ttf_glyph_cache: TtfGlyphCache::new(),
            palette_rows: palette_rows::PaletteRows::default(),
            tiles: tiles::TileCache::new(config.backend_caps.max_texture_size),
            released_textures: Vec::new(),
            image_install_stats: ImageInstallStats::default(),
            render_order: Vec::new(),
            render_order_dirty: true,
            pending: pending_work::PendingWork::default(),
            runs: layer_runs::RunState::default(),
        })
    }

    pub(crate) fn owner(&self) -> &ResourceOwner {
        &self.owner
    }

    pub fn clear_color(&self) -> Color {
        self.clear_color
    }

    pub fn viewport(&self) -> ViewportConfig {
        self.viewport
    }

    pub fn max_logical_viewport_size(&self) -> UVec2 {
        self.backend_caps.max_logical_viewport_size
    }

    /// The largest texture side the host's GPU accepts. Images larger than
    /// this still draw, as tiles (ADR 0030); games that pack or split their
    /// own images can size them from it.
    pub fn max_texture_size(&self) -> u32 {
        self.backend_caps
            .max_texture_size
            .x
            .min(self.backend_caps.max_texture_size.y)
    }

    pub fn set_logical_viewport(&mut self, viewport: ViewportConfig) -> Result<()> {
        viewport::validate_logical_viewport(viewport, self.backend_caps.max_logical_viewport_size)?;
        self.viewport = viewport;
        Ok(())
    }

    pub fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
    }

    /// Where hosts rasterize: at the output's resolution or at the logical
    /// size. Starts as `GameConfig::render_resolution`.
    pub fn render_resolution(&self) -> RenderResolution {
        self.render_resolution
    }

    /// Switch rasterization from the next rendered frame. Games can offer
    /// both as a display option.
    pub fn set_render_resolution(&mut self, resolution: RenderResolution) {
        self.render_resolution = resolution;
    }

    /// How hosts scale the offscreen image onto the output. Starts as
    /// `GameConfig::present_filter`.
    pub fn present_filter(&self) -> PresentFilter {
        self.present_filter
    }

    /// Switch the filter from the next rendered frame.
    pub fn set_present_filter(&mut self, filter: PresentFilter) {
        self.present_filter = filter;
    }

    #[cfg(test)]
    pub(crate) fn text_warned_missing_glyphs(&self, item: ItemId) -> Vec<char> {
        self.texts.get(&item).map_or_else(Vec::new, |text| {
            let warned = text.warned_missing_glyphs.borrow();
            warned.iter().map(|&(_, ch)| ch).collect()
        })
    }

    /// How much texture data the host uploads per frame and keeps on the
    /// GPU. Starts as `GameConfig::texture_budget`.
    pub fn texture_budget(&self) -> TextureBudget {
        self.texture_budget
    }

    /// Change the texture budget from the next rendered frame, for example
    /// to upload faster behind a loading screen and return to the usual
    /// budget for play.
    pub fn set_texture_budget(&mut self, budget: TextureBudget) {
        self.texture_budget = budget;
    }

    pub fn create_layer(&mut self, config: LayerConfig) -> Result<LayerId> {
        let id = LayerId(OwnedId::new(self.owner.id(), self.next_layer_id));
        self.next_layer_id += 1;
        self.layers.insert(
            id,
            Layer {
                config,
                transform: Transform2D::identity(),
                color: LayerColor::identity(),
                clip: None,
                visible: true,
                changes: layer_runs::LayerChanges::default(),
            },
        );
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn set_layer_transform(&mut self, layer: LayerId, transform: Transform2D) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        if layer_state.transform != transform {
            layer_state.transform = transform;
            layer_state.changes.transform_moved();
        }
        Ok(())
    }

    /// Apply a color effect to everything on a layer: fade it to black or
    /// white, tint it, or fade it out. Like `set_layer_transform`, this
    /// changes a value the graphics chip reads as it draws, so it never
    /// rebuilds the layer (ADR 0051).
    pub fn set_layer_color(&mut self, layer: LayerId, color: LayerColor) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        layer_state.color = color;
        Ok(())
    }

    pub fn set_layer_clip(&mut self, layer: LayerId, clip: LayerClip) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        if layer_state.clip != Some(clip) {
            layer_state.clip = Some(clip);
            layer_state.changes.content_changed();
        }
        Ok(())
    }

    /// Show or hide every item on a layer without changing the items' own
    /// `visible`: an item draws when both it and its layer are visible.
    pub fn set_layer_visible(&mut self, layer: LayerId, visible: bool) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        if layer_state.visible != visible {
            layer_state.visible = visible;
            layer_state.changes.content_changed();
        }
        Ok(())
    }

    pub fn clear_layer_clip(&mut self, layer: LayerId) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        let layer_state = self.layers.get_mut(&layer).ok_or(StaleHandle {
            kind: HandleKind::Layer,
            id: layer.raw(),
        })?;
        if layer_state.clip.is_some() {
            layer_state.clip = None;
            layer_state.changes.content_changed();
        }
        Ok(())
    }

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if layer.owner() != self.owner.id() {
            return Ok(());
        }
        if self.layers.remove(&layer).is_some() {
            self.sprites.retain(|_, sprite| sprite.layer != layer);
            self.texts.retain(|_, text| text.layer != layer);
            self.meshes.retain(|_, mesh| mesh.layer != layer);
            self.render_order_dirty = true;
        }
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<()> {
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
        extract::render_sprites(self)
    }

    #[doc(hidden)]
    pub fn render_quads(&mut self) -> Vec<RenderQuad> {
        let mut quads = Vec::new();
        self.render_quads_into(&mut quads);
        quads
    }

    #[doc(hidden)]
    pub fn render_quads_into(&mut self, quads: &mut Vec<RenderQuad>) {
        extract::render_quads_into(self, quads);
    }

    #[doc(hidden)]
    pub fn render_primitives(&mut self) -> Vec<RenderPrimitive> {
        self.render_primitives_for_context(RendererOutputContext::default_for_viewport(
            self.viewport,
        ))
    }

    pub(crate) fn render_primitives_for_context(
        &mut self,
        output_context: RendererOutputContext,
    ) -> Vec<RenderPrimitive> {
        extract::render_primitives_for_context(self, output_context)
    }

    #[doc(hidden)]
    pub fn render_primitives_into(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        self.render_primitives_into_for_context(
            primitives,
            RendererOutputContext::default_for_viewport(self.viewport),
        );
    }

    /// Returns how many items were culled.
    pub(crate) fn render_primitives_into_for_context(
        &mut self,
        primitives: &mut Vec<RenderPrimitive>,
        output_context: RendererOutputContext,
    ) -> u32 {
        extract::render_primitives_into_for_context(self, primitives, output_context)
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
                    layer: sprite.layer,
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
                    layer: text.layer,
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
                    layer: mesh.layer,
                    kind: OrderedItemKind::Mesh(*item),
                })
            }));
        // Insertion order makes every key unique, so an unstable sort gives
        // the same order as a stable one without its scratch allocation.
        self.render_order
            .sort_unstable_by_key(|item| (item.priority, item.z, item.insertion_order));
        self.render_order_dirty = false;
        self.rebuild_runs();
    }

    fn remove_items_using_image(&mut self, image: Image) {
        let owner = self.owner.clone();
        let region_shows = |region| {
            owner.with_store(|stores| {
                stores
                    .sprite_region(region)
                    .and_then(|state| state.source_image)
                    == Some(image)
            })
        };
        self.remove_items_where(
            |sprite| match sprite.source {
                SpriteSource::Image(source) => source == image,
                SpriteSource::SpriteRegion(region) => region_shows(region),
                SpriteSource::PaletteVariant(_) => false,
            },
            |mesh| match mesh.source {
                MeshSource::Image(source) => source == image,
                MeshSource::SpriteRegion(region) => region_shows(region),
                MeshSource::PaletteVariant(_) => false,
            },
            |_| false,
        );
    }

    fn remove_sprite_sheets_using_image(&mut self, image: Image) {
        let sheets = self.owner.with_store(|stores| {
            stores
                .sprite_sheet_handles()
                .into_iter()
                .filter(|sheet| stores.sprite_sheet(*sheet).map(|state| state.image) == Some(image))
                .collect::<Vec<_>>()
        });
        for sheet in sheets {
            let _ = self.destroy_sprite_sheet(sheet);
        }
    }

    fn ensure_layer_owner(&self, layer: LayerId) -> Result<()> {
        if layer.owner() != self.owner.id() {
            return Err(foreign_handle_error(
                HandleKind::Layer,
                layer.raw(),
                "LayerId",
                "Renderer",
            ));
        }
        Ok(())
    }

    fn ensure_item_owner(&self, item: ItemId) -> Result<()> {
        if item.owner() != self.owner.id() {
            return Err(foreign_handle_error(
                HandleKind::Item,
                item.raw(),
                "ItemId",
                "Renderer",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct OrderedItem {
    priority: i32,
    z: i32,
    insertion_order: u64,
    layer: LayerId,
    kind: OrderedItemKind,
}

#[derive(Debug, Clone, Copy)]
enum OrderedItemKind {
    Sprite(ItemId),
    Text(ItemId),
    Mesh(ItemId),
}

#[derive(Debug, Clone)]
struct Layer {
    config: LayerConfig,
    transform: Transform2D,
    /// Applied by hosts as each run is drawn, never baked into cached runs.
    color: LayerColor,
    clip: Option<LayerClip>,
    /// Hidden layers draw none of their items (`set_layer_visible`).
    visible: bool,
    /// What changed since hosts last extracted the layer (`layer_runs.rs`).
    changes: layer_runs::LayerChanges,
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
    pub max_logical_viewport_size: UVec2,
}

impl Default for RendererBackendCaps {
    fn default() -> Self {
        Self {
            max_texture_size: UVec2::splat(4096),
            max_logical_viewport_size: UVec2::splat(16_384),
        }
    }
}
