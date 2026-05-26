//! Retained 2D renderer state and render extraction types.
//!
//! The framework renderer stores CPU-side mirrors for layers, sprites, atlases,
//! and future retained items. Host renderers consume extracted `RenderSprite`
//! data and keep backend-specific GPU state outside the core crate.

use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Arc, Mutex, Weak};

use crate::text::{
    prepare_text_glyphs, render_text_quads, CachedGlyph, GlyphAtlasPage, GlyphKey, TextInit,
    TextItem, TextMutation,
};
use crate::{Font, Image, ImageData, ImageSnapshot, Result, Transform2D, TtfFontData};

#[derive(Clone)]
pub struct Atlas {
    image: Image,
}

impl Atlas {
    pub fn image(&self) -> &Image {
        &self.image
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas").field("image", &self.image).finish()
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

#[derive(Clone)]
pub struct AtlasRegion {
    inner: Arc<AtlasRegionInner>,
}

impl AtlasRegion {
    fn new(atlas: Atlas, rect: AtlasRegionRect) -> Self {
        let state = if let Some(error) = atlas.image.error() {
            AtlasRegionState::Failed(format!("atlas source image failed: {error}"))
        } else if atlas.image.is_ready() {
            match validate_atlas_rect(rect, atlas.image.dimensions()) {
                Ok(()) => AtlasRegionState::Ready,
                Err(error) => AtlasRegionState::Failed(error.to_string()),
            }
        } else {
            AtlasRegionState::Pending
        };

        Self {
            inner: Arc::new(AtlasRegionInner {
                atlas,
                rect,
                state: Mutex::new(state),
            }),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.inner.state.lock().expect("atlas region lock poisoned"),
            AtlasRegionState::Ready
        )
    }

    pub fn is_failed(&self) -> bool {
        matches!(
            *self.inner.state.lock().expect("atlas region lock poisoned"),
            AtlasRegionState::Failed(_)
        )
    }

    pub fn error(&self) -> Option<String> {
        match &*self.inner.state.lock().expect("atlas region lock poisoned") {
            AtlasRegionState::Failed(error) => Some(error.clone()),
            AtlasRegionState::Pending | AtlasRegionState::Ready => None,
        }
    }

    pub fn rect(&self) -> AtlasRegionRect {
        self.inner.rect
    }

    fn atlas(&self) -> &Atlas {
        &self.inner.atlas
    }

    fn source_image(&self) -> &Image {
        self.atlas().image()
    }

    fn validate_if_possible(&self) {
        let mut state = self.inner.state.lock().expect("atlas region lock poisoned");
        if !matches!(*state, AtlasRegionState::Pending) {
            return;
        }

        if let Some(error) = self.source_image().error() {
            *state = AtlasRegionState::Failed(format!("atlas source image failed: {error}"));
            return;
        }

        if self.source_image().is_ready() {
            *state = match validate_atlas_rect(self.rect(), self.source_image().dimensions()) {
                Ok(()) => AtlasRegionState::Ready,
                Err(error) => AtlasRegionState::Failed(error.to_string()),
            };
        }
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

#[derive(Debug)]
struct AtlasRegionInner {
    atlas: Atlas,
    rect: AtlasRegionRect,
    state: Mutex<AtlasRegionState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AtlasRegionState {
    Pending,
    Ready,
    Failed(String),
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
pub enum SpriteSource {
    Image(Image),
    AtlasRegion(AtlasRegion),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpriteInit {
    pub layer: LayerId,
    pub z: i32,
    pub position: (f32, f32),
    pub scale: (f32, f32),
    pub rotation: f32,
    pub origin: (f32, f32),
    pub color_mod: Color,
}

impl SpriteInit {
    pub fn new(layer: LayerId) -> Self {
        Self {
            layer,
            z: 0,
            position: (0.0, 0.0),
            scale: (1.0, 1.0),
            rotation: 0.0,
            origin: (0.0, 0.0),
            color_mod: Color::WHITE,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct SpriteMutation {
    source: Option<SpriteSource>,
    z: Option<i32>,
    position: Option<(f32, f32)>,
    scale: Option<(f32, f32)>,
    rotation: Option<f32>,
    origin: Option<(f32, f32)>,
    color_mod: Option<Color>,
}

impl SpriteMutation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_source(&mut self, source: SpriteSource) {
        self.source = Some(source);
    }

    pub fn set_z(&mut self, z: i32) {
        self.z = Some(z);
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.position = Some((x, y));
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = Some((scale, scale));
    }

    pub fn set_non_uniform_scale(&mut self, x: f32, y: f32) {
        self.scale = Some((x, y));
    }

    pub fn set_rotation(&mut self, radians: f32) {
        self.rotation = Some(radians);
    }

    pub fn set_origin(&mut self, x: f32, y: f32) {
        self.origin = Some((x, y));
    }

    pub fn set_color_mod(&mut self, color: Color) {
        self.color_mod = Some(color);
    }
}

#[derive(Debug, Clone)]
pub struct RenderSprite {
    pub item: ItemId,
    pub image: Image,
    pub image_data: ImageData,
    pub source_rect: AtlasRegionRect,
    pub position: (f32, f32),
    pub size: (f32, f32),
    pub color_mod: Color,
}

#[derive(Debug, Clone)]
pub struct RenderQuad {
    pub item: ItemId,
    pub texture: RenderTexture,
    pub source_rect: AtlasRegionRect,
    pub positions: [(f32, f32); 4],
    pub color_mod: Color,
}

#[derive(Debug, Clone)]
pub enum RenderTexture {
    Image {
        snapshot: ImageSnapshot,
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

#[derive(Debug, thiserror::Error)]
#[error("stale handle: {kind:?} #{id}")]
pub struct StaleHandle {
    pub kind: HandleKind,
    pub id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    Layer,
    Item,
    AudioGroup,
}

#[derive(Debug)]
pub struct Renderer {
    viewport: ViewportConfig,
    clear_color: Color,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: HashMap<LayerId, Layer>,
    sprites: HashMap<ItemId, Sprite>,
    texts: HashMap<ItemId, TextItem>,
    atlas_regions: Vec<Weak<AtlasRegionInner>>,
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
            clear_color: config.clear_color,
            next_layer_id: 1,
            next_item_id: 1,
            next_insertion_order: 1,
            layers: HashMap::new(),
            sprites: HashMap::new(),
            texts: HashMap::new(),
            atlas_regions: Vec::new(),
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

    pub fn create_ttf_font(&mut self, data: TtfFontData) -> Result<Font> {
        Ok(Font::ready(data))
    }

    #[doc(hidden)]
    pub fn install_font(&mut self, font: &Font, data: TtfFontData) -> Result<()> {
        font.set_ready(data);
        Ok(())
    }

    pub fn create_atlas(&mut self, image: Image) -> Result<Atlas> {
        Ok(Atlas { image })
    }

    pub fn atlas_region(&mut self, atlas: &Atlas, rect: AtlasRegionRect) -> Result<AtlasRegion> {
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        if atlas.image().is_ready() {
            validate_atlas_rect(rect, atlas.image().dimensions())?;
        }

        let region = AtlasRegion::new(atlas.clone(), rect);
        self.atlas_regions.push(Arc::downgrade(&region.inner));
        Ok(region)
    }

    pub fn create_layer(&mut self, config: LayerConfig) -> Result<LayerId> {
        let id = LayerId(self.next_layer_id);
        self.next_layer_id += 1;
        self.layers.insert(
            id,
            Layer {
                config,
                transform: Transform2D::identity(),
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

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if self.layers.remove(&layer).is_some() {
            self.sprites.retain(|_, sprite| sprite.layer != layer);
            self.texts.retain(|_, text| text.layer != layer);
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

        let id = ItemId(self.next_item_id);
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        self.sprites.insert(
            id,
            Sprite {
                source,
                layer: init.layer,
                z: init.z,
                position: init.position,
                scale: init.scale,
                rotation: init.rotation,
                origin: init.origin,
                color_mod: init.color_mod,
                insertion_order,
            },
        );
        self.render_order_dirty = true;
        Ok(id)
    }

    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> Result<()> {
        let sprite = self.sprites.get_mut(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;

        if let Some(source) = mutation.source {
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
        if let Some(color_mod) = mutation.color_mod {
            sprite.color_mod = color_mod;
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
        Ok(())
    }

    pub fn destroy_item(&mut self, item: ItemId) -> Result<()> {
        let removed = self.sprites.remove(&item).is_some() || self.texts.remove(&item).is_some();
        if removed {
            self.render_order_dirty = true;
        }
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<()> {
        for sprite in self.sprites.values() {
            match &sprite.source {
                SpriteSource::Image(image) => image.finish_installing(),
                SpriteSource::AtlasRegion(region) => region.source_image().finish_installing(),
            }
        }
        for text in self.texts.values() {
            if let Some(data) = text.font.take_installing() {
                text.font.set_ready(data);
            }
        }
        self.atlas_regions.retain(|region| {
            let Some(inner) = region.upgrade() else {
                return false;
            };
            let region = AtlasRegion { inner };
            region.source_image().finish_installing();
            region.validate_if_possible();
            true
        });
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
                        size: (
                            source_rect.width as f32 * sprite.scale.0,
                            source_rect.height as f32 * sprite.scale.1,
                        ),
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
        quads.clear();
        self.rebuild_render_order_if_dirty();

        for ordered in &self.render_order {
            let OrderedItemKind::Text(item) = ordered.kind else {
                continue;
            };
            let Some(text) = self.texts.get(&item) else {
                continue;
            };
            if !self.layers.contains_key(&text.layer) {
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

        for index in 0..self.render_order.len() {
            let ordered = self.render_order[index];
            match ordered.kind {
                OrderedItemKind::Sprite(item) => {
                    let Some(sprite) = self.sprites.get(&item) else {
                        continue;
                    };
                    if !self.layers.contains_key(&sprite.layer) {
                        continue;
                    }
                    let Some((snapshot, source_rect)) = render_source_snapshot(&sprite.source)
                    else {
                        continue;
                    };
                    let layer_transform = self
                        .layers
                        .get(&sprite.layer)
                        .map(|layer| layer.transform)
                        .unwrap_or_default();
                    quads.push(RenderQuad {
                        item,
                        texture: RenderTexture::Image {
                            snapshot,
                            filter: TextureFilter::Nearest,
                        },
                        source_rect,
                        positions: sprite_quad_positions(sprite, source_rect, layer_transform),
                        color_mod: sprite.color_mod,
                    });
                }
                OrderedItemKind::Text(item) => {
                    let Some(text) = self.texts.get(&item).cloned() else {
                        continue;
                    };
                    let Some(layer) = self.layers.get(&text.layer) else {
                        continue;
                    };
                    self.render_text_quads_into(item, &text, layer.transform, quads);
                }
            }
        }
    }

    fn render_text_quads_into(
        &mut self,
        item: ItemId,
        text: &TextItem,
        transform: Transform2D,
        quads: &mut Vec<RenderQuad>,
    ) {
        render_text_quads(
            item,
            text,
            &mut self.glyph_cache,
            &mut self.glyph_pages,
            &mut self.next_glyph_page_id,
            transform,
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
            .sort_by_key(|item| (item.priority, item.z, item.insertion_order));
        self.render_order_dirty = false;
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
            let image = region.source_image().clone();
            let image_data = image.ready_data()?;
            Some((image, image_data, region.rect()))
        }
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
            let snapshot = region.source_image().ready_snapshot()?;
            Some((snapshot, region.rect()))
        }
    }
}

#[derive(Debug, Clone)]
struct Layer {
    config: LayerConfig,
    transform: Transform2D,
}

#[derive(Debug, Clone)]
struct Sprite {
    source: SpriteSource,
    layer: LayerId,
    z: i32,
    position: (f32, f32),
    scale: (f32, f32),
    rotation: f32,
    origin: (f32, f32),
    color_mod: Color,
    insertion_order: u64,
}

fn sprite_quad_positions(
    sprite: &Sprite,
    source_rect: AtlasRegionRect,
    layer_transform: Transform2D,
) -> [(f32, f32); 4] {
    let local = Transform2D::translation(sprite.position.0, sprite.position.1)
        * Transform2D::rotation(sprite.rotation)
        * Transform2D::scale(sprite.scale.0, sprite.scale.1)
        * Transform2D::translation(-sprite.origin.0, -sprite.origin.1);
    let transform = layer_transform * local;
    let w = source_rect.width as f32;
    let h = source_rect.height as f32;
    [
        transform.transform_point((0.0, 0.0)),
        transform.transform_point((w, 0.0)),
        transform.transform_point((0.0, h)),
        transform.transform_point((w, h)),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RendererConfig {
    pub viewport: ViewportConfig,
    pub clear_color: Color,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            viewport: ViewportConfig::default(),
            clear_color: Color::rgb(0.05, 0.06, 0.08),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportConfig {
    pub size: (u32, u32),
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self { size: (640, 480) }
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
}
