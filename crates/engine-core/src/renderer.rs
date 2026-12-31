//! Retained 2D renderer state and game-facing renderer APIs.
//!
//! The framework renderer stores CPU-side mirrors for layers, sprites, text,
//! meshes, atlases, and image/font resources. Host renderers consume extracted
//! backend-neutral primitives through focused extraction modules; backend-specific
//! GPU objects stay outside the core crate.

use glam::UVec2;

use crate::resources::{foreign_handle_error, OwnedId, ResourceOwner};
use crate::text::{TextItem, TtfGlyphCache};
use crate::{Image, Result, Transform2D};
use draw_order::{OrderedItem, OrderedItemKind};
use item_store::{IdMap, ItemStore};
use mesh::Mesh;

mod atlas;
mod atlas_admission;
pub(crate) mod atlas_pages;
mod changed_layers;
mod color;
mod draw_order;
mod draw_state;
mod extract;
pub(crate) mod gpu_uses;
pub mod indexed;
mod install;
mod item_store;
mod items;
mod layer_runs;
mod mesh;
pub(crate) mod output_scale;
mod palette_rows;
mod palette_text;
mod pending_work;
mod primitives;
mod resources;
mod run_list;
mod source_uses;
mod sprite;
mod sprite_sheet;
mod stats;
mod text_metrics;
mod texture_budget;
mod texture_changes;
pub(crate) mod texture_id;
mod tiles;
mod viewport;

pub use atlas::{Atlas, AtlasConfig, AtlasMemory};
pub use atlas_admission::{AtlasAdmission, AtlasPageId, AtlasPageMemory};
pub use color::{Color, ColorTransform, GrayscaleWeights, LayerColor};
pub use draw_state::{
    BlendMode, BlendWeight, ClipRect, ItemClip, LayerClip, RenderClipRect, RenderPrimitiveState,
};
pub use gpu_uses::{GpuCompletion, GpuSubmission};
pub use indexed::{
    IndexedImage, IndexedImageData, IndexedImageView, MaskPolicy, Palette, PaletteVariant,
};
pub use layer_runs::{RenderRun, RunExtraction, RunKey, RunStamp};
pub use mesh::{
    MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, MeshWrap, TextureWrap,
};
pub use output_scale::RendererOutputContext;
pub use palette_rows::PaletteMemory;
pub(crate) use palette_text::PaletteTextSource;
pub use primitives::{
    BitmapFontPageTexture, GlyphAtlasTexture, IndexTextureSnapshot, PalettePageTexture,
    PrimitiveSink, QuadDraw, RenderMesh, RenderPrimitive, RenderQuad, RenderSprite, RenderTexture,
    RenderVertex, SolidPaletteRows, TextureFilter, UvRect, PALETTE_PAGE_SIZE,
};
pub use run_list::RunList;
use sprite::Sprite;
pub use sprite::{SpriteInit, SpriteMutation, SpriteSource};
pub use sprite_sheet::{SpriteRegion, SpriteRegionRect, SpriteSheet};
pub use stats::{ImageInstallStats, RenderPrimitiveStats, RenderStats};
pub use text_metrics::FontMetrics;
pub use texture_budget::TextureBudget;
pub use texture_changes::TextureChanges;
pub use viewport::{
    project_logical_clip_to_physical_scissor, project_presentation_pointer, ClearMode, FrameImage,
    InvalidLogicalViewport, PhysicalScissorRect, PointerProjectionInput, PresentColor,
    PresentFilter, PresentationRect, Projection, ProjectionFit, RenderResolution,
    ScissorProjectionInput, ViewportConfig,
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
    wrap: MeshWrap,
) -> Result<()> {
    match source {
        MeshSource::SpriteRegion(region) => {
            renderer.ensure_region_live(region)?;
            if wrap.repeats() {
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
    clear_mode: ClearMode,
    frame_image: FrameImage,
    /// Set by `repeat_frame`, taken by the host's next render.
    repeat_requested: bool,
    present_color: PresentColor,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: IdMap<LayerId, Layer>,
    sprites: ItemStore<Sprite>,
    texts: ItemStore<TextItem>,
    meshes: ItemStore<Mesh>,
    /// How many sprites and meshes draw each image, region and variant.
    source_uses: source_uses::SourceUses,
    ttf_glyph_cache: TtfGlyphCache,
    palette_rows: palette_rows::PaletteRows,
    /// Index textures and default rows of palette-lookup bitmap fonts.
    palette_fonts: palette_text::PaletteFonts,
    tiles: tiles::TileCache,
    /// Texture ids freed since hosts last took them: unloaded images, freed
    /// atlas pages, and their tiles. Hosts delete those GPU textures at once
    /// instead of waiting for the resident budget to evict them.
    released_textures: Vec<u64>,
    image_install_stats: ImageInstallStats,
    /// The order of layers and runs (`draw_order.rs`); each layer keeps its
    /// own items in order.
    draw_order: draw_order::DrawOrder,
    /// Prewarm requests and what the last render left undone
    /// (`pending_work.rs`).
    pending: pending_work::PendingWork,
    /// Runs of the draw order and the revisions that say when hosts must
    /// extract them again (`layer_runs.rs`).
    runs: layer_runs::RunState,
    /// Which textures a submitted frame may still be reading (ADR 0071).
    gpu_uses: gpu_uses::GpuUses,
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
            clear_mode: ClearMode::Always,
            frame_image: FrameImage::WhenNeeded,
            repeat_requested: false,
            present_color: PresentColor::identity(),
            next_layer_id: 1,
            next_item_id: 1,
            next_insertion_order: 1,
            layers: IdMap::default(),
            sprites: ItemStore::default(),
            texts: ItemStore::default(),
            meshes: ItemStore::default(),
            source_uses: source_uses::SourceUses::default(),
            ttf_glyph_cache: TtfGlyphCache::new(),
            palette_rows: palette_rows::PaletteRows::default(),
            palette_fonts: palette_text::PaletteFonts::default(),
            tiles: tiles::TileCache::new(config.backend_caps.max_texture_size),
            released_textures: Vec::new(),
            image_install_stats: ImageInstallStats::default(),
            draw_order: draw_order::DrawOrder::default(),
            pending: pending_work::PendingWork::default(),
            runs: layer_runs::RunState::default(),
            gpu_uses: gpu_uses::GpuUses::default(),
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

    /// Whether frames start from the clear color or from the frame before.
    /// Starts as `ClearMode::Always`.
    pub fn clear_mode(&self) -> ClearMode {
        self.clear_mode
    }

    /// Stop or resume clearing, from the next rendered frame. `Never` costs
    /// an offscreen image and, where the render resolution has none, a copy
    /// to the output each frame; see `ClearMode::Never`.
    pub fn set_clear_mode(&mut self, mode: ClearMode) {
        self.clear_mode = mode;
    }

    /// Whether cleared frames are drawn into the kept offscreen image too.
    /// Starts as `FrameImage::WhenNeeded`.
    pub fn frame_image(&self) -> FrameImage {
        self.frame_image
    }

    /// Ask for every frame to be drawn into the kept image (`Kept`), from
    /// the next rendered frame, before a game stops clearing; see
    /// `FrameImage::Kept` for its cost.
    pub fn set_frame_image(&mut self, image: FrameImage) {
        self.frame_image = image;
    }

    /// The image hosts draw this frame into: `Kept` while frames aren't
    /// cleared or the picture is shown with a color change, whatever
    /// `frame_image` says.
    pub fn required_frame_image(&self) -> FrameImage {
        if self.clear_mode == ClearMode::Never || !self.present_color.is_identity() {
            return FrameImage::Kept;
        }
        self.frame_image
    }

    /// The color change applied to the whole picture as it is shown.
    /// Starts as `PresentColor::identity()`.
    pub fn present_color(&self) -> PresentColor {
        self.present_color
    }

    /// Change the whole picture as it is shown, from the next rendered
    /// frame, without changing what was drawn; see `PresentColor`. Where the
    /// render resolution has no offscreen image, anything but the identity
    /// costs one, and a copy to the output each frame, until the identity
    /// is back; the image then stays allocated.
    pub fn set_present_color(&mut self, color: PresentColor) {
        self.present_color = color;
    }

    /// Show the last frame again on the next render instead of drawing it.
    /// It is for a frame in which the game advanced nothing (under
    /// `ClearMode::Never`, drawing it again would draw over the kept image
    /// twice, so translucent pictures would build up with the display's
    /// rate), and for one the game isn't ready to show, such as one waiting
    /// for uploads or for a file: what the layers hold then isn't shown,
    /// whatever changed. Hosts present the kept image as it is under either
    /// clear mode, and still upload what was prewarmed. It holds for one
    /// render.
    ///
    /// Only what holds the last frame can show it again: an offscreen image
    /// the render resolution has (`Logical`, `LogicalCapped` on native hosts)
    /// or one `FrameImage::Kept` asks for, while it wasn't just made or
    /// resized; on the web host at those resolutions, also the canvas a
    /// frame went straight to, while its store kept its size, the page
    /// wasn't hidden and the frame was shown under the identity present
    /// color (ADR 0084). Otherwise hosts draw as usual, which is the same
    /// only if nothing changed; a game that must not show a frame keeps an
    /// image with `FrameImage::Kept`.
    pub fn repeat_frame(&mut self) {
        self.repeat_requested = true;
    }

    /// Whether the next render was asked to show the last frame again,
    /// clearing the request.
    pub(crate) fn take_repeat_request(&mut self) -> bool {
        std::mem::take(&mut self.repeat_requested)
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
                changes: layer_runs::LayerChanges::new(id),
                order: draw_order::LayerOrder::default(),
            },
        );
        self.draw_order.layer_created(config.priority, id);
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
            layer_state
                .changes
                .transform_moved(&mut self.runs.changed_layers);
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
        if layer_state.color != color {
            layer_state.color = color;
            layer_state
                .changes
                .color_changed(&mut self.runs.changed_layers);
        }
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
            layer_state
                .changes
                .content_changed(&mut self.runs.changed_layers);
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
            layer_state
                .changes
                .content_changed(&mut self.runs.changed_layers);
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
            layer_state
                .changes
                .content_changed(&mut self.runs.changed_layers);
        }
        Ok(())
    }

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if layer.owner() != self.owner.id() {
            return Ok(());
        }
        if let Some(state) = self.layers.remove(&layer) {
            self.runs
                .changed_layers
                .forget(layer, state.changes.marks());
            for entry in state.order.all_entries() {
                match entry.kind {
                    OrderedItemKind::Sprite(item) => {
                        if let Some(sprite) = self.sprites.remove(&item) {
                            self.source_uses.remove((&sprite.source).into());
                        }
                    }
                    OrderedItemKind::Text(item) => {
                        if let Some(row) =
                            self.texts.remove(&item).and_then(|text| text.palette_row)
                        {
                            self.palette_rows.release(row);
                        }
                    }
                    OrderedItemKind::Mesh(item) => {
                        if let Some(mesh) = self.meshes.remove(&item) {
                            self.source_uses.remove(mesh.source.into());
                        }
                    }
                }
            }
            self.draw_order
                .layer_destroyed(state.config.priority, layer);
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

    pub(crate) fn render_primitives_into_for_context(
        &mut self,
        primitives: &mut Vec<RenderPrimitive>,
        output_context: RendererOutputContext,
    ) -> extract::FlatExtraction {
        extract::render_primitives_into_for_context(self, primitives, output_context)
    }

    /// Whether a sprite or mesh draws `image`, itself or through one of its
    /// sprite regions.
    fn image_is_drawn(&self, image: Image) -> bool {
        use source_uses::DrawnSource;
        self.source_uses.is_drawn(DrawnSource::Image(image))
            || self.owner.with_store(|stores| {
                stores
                    .sprite_regions_of(image)
                    .iter()
                    .any(|&region| self.source_uses.is_drawn(DrawnSource::SpriteRegion(region)))
            })
    }

    /// Whether the counts of what items draw match the items: for tests.
    #[cfg(test)]
    pub(crate) fn source_uses_match_items(&self) -> bool {
        let mut recount = source_uses::SourceUses::default();
        for (_, sprite) in self.sprites.iter() {
            recount.add((&sprite.source).into());
        }
        for (_, mesh) in self.meshes.iter() {
            recount.add(mesh.source.into());
        }
        recount == self.source_uses
    }

    fn remove_items_using_image(&mut self, image: Image) {
        if !self.image_is_drawn(image) {
            return;
        }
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
        if !self
            .owner
            .with_store(|stores| stores.has_sprite_sheet_of(image))
        {
            return;
        }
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
    /// The layer's items in draw order (`draw_order.rs`).
    order: draw_order::LayerOrder,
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
    /// Whether the host copies textures to the GPU and draws from there, so
    /// that it reads an image's pixels only to upload them. The engine then
    /// lets go of pixels a game can make again (`ImageData::made_again_by`).
    /// False for a host that draws on the CPU, from the pixels themselves.
    pub uploads_textures: bool,
    /// Whether the host uploads what `TexturePixels::read_for_upload` gives of
    /// an image, and its GPU reads a texture of one byte per texel as that
    /// grey, opaque, in every shader: `LUMINANCE` on GLES, WebGL and
    /// compatibility GL, but not `R8`, which reads as red. The engine then
    /// keeps opaque grey images so, in a quarter of the memory. It is the same
    /// for as long as the renderer lives, through graphics resets.
    pub grey_textures: bool,
}

impl Default for RendererBackendCaps {
    fn default() -> Self {
        Self {
            max_texture_size: UVec2::splat(4096),
            max_logical_viewport_size: UVec2::splat(16_384),
            uploads_textures: false,
            grey_textures: false,
        }
    }
}
