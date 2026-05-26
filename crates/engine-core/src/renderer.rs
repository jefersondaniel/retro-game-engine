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
    layout_text, CachedGlyph, GlyphAtlasPage, GlyphKey, TextAlign, TextInit, TextItem,
    TextMutation, GLYPH_ATLAS_SIZE,
};
use crate::{Font, Image, ImageData, Result, TtfFontData};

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
    pub scale: f32,
    pub color_mod: Color,
}

impl SpriteInit {
    pub fn new(layer: LayerId) -> Self {
        Self {
            layer,
            z: 0,
            position: (0.0, 0.0),
            scale: 1.0,
            color_mod: Color::WHITE,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct SpriteMutation {
    source: Option<SpriteSource>,
    z: Option<i32>,
    position: Option<(f32, f32)>,
    scale: Option<f32>,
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
        self.scale = Some(scale);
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
    pub position: (f32, f32),
    pub size: (f32, f32),
    pub color_mod: Color,
}

#[derive(Debug, Clone)]
pub enum RenderTexture {
    Image {
        image: Image,
        data: ImageData,
        filter: TextureFilter,
    },
    GlyphAtlas {
        page: GlyphAtlasTexture,
        filter: TextureFilter,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Renderer {
    pub fn new(config: RendererConfig) -> Result<Self> {
        Ok(Self {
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
            _not_send_sync: PhantomData,
        })
    }

    pub fn clear_color(&self) -> Color {
        self.clear_color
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
        self.layers.insert(id, Layer { config });
        Ok(id)
    }

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if self.layers.remove(&layer).is_some() {
            self.sprites.retain(|_, sprite| sprite.layer != layer);
            self.texts.retain(|_, text| text.layer != layer);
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
                color_mod: init.color_mod,
                insertion_order,
            },
        );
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
        }
        if let Some(position) = mutation.position {
            sprite.position = position;
        }
        if let Some(scale) = mutation.scale {
            sprite.scale = scale;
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
        self.sprites.remove(&item);
        self.texts.remove(&item);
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
                            source_rect.width as f32 * sprite.scale,
                            source_rect.height as f32 * sprite.scale,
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

        for (item, sprite) in &self.sprites {
            let Some(layer) = self.layers.get(&sprite.layer) else {
                continue;
            };
            let Some((image, image_data, source_rect)) = render_source(&sprite.source) else {
                continue;
            };
            quads.push((
                layer.config.priority,
                sprite.z,
                sprite.insertion_order,
                0,
                RenderQuad {
                    item: *item,
                    texture: RenderTexture::Image {
                        image,
                        data: image_data,
                        filter: TextureFilter::Nearest,
                    },
                    source_rect,
                    position: sprite.position,
                    size: (
                        source_rect.width as f32 * sprite.scale,
                        source_rect.height as f32 * sprite.scale,
                    ),
                    color_mod: sprite.color_mod,
                },
            ));
        }

        let texts = self
            .texts
            .iter()
            .map(|(item, text)| (*item, text.clone()))
            .collect::<Vec<_>>();
        for (item, text) in texts {
            let Some(layer) = self.layers.get(&text.layer) else {
                continue;
            };
            let priority = layer.config.priority;
            let z = text.z;
            let insertion_order = text.insertion_order;
            for (glyph_order, quad) in self.render_text_quads(item, &text).into_iter().enumerate() {
                quads.push((priority, z, insertion_order, glyph_order as u64, quad));
            }
        }

        quads.sort_by_key(|(priority, z, insertion_order, glyph_order, _)| {
            (*priority, *z, *insertion_order, *glyph_order)
        });
        quads.into_iter().map(|(_, _, _, _, quad)| quad).collect()
    }

    fn render_text_quads(&mut self, item: ItemId, text: &TextItem) -> Vec<RenderQuad> {
        let Some(font_data) = text.font.ready_data() else {
            return Vec::new();
        };
        let lines = layout_text(&font_data, &text.text, text.font_size, text.options);
        let line_metrics = font_data
            .font()
            .horizontal_line_metrics(text.font_size as f32);
        let (ascent, line_height) = line_metrics
            .map(|metrics| (metrics.ascent, metrics.new_line_size))
            .unwrap_or((text.font_size as f32, text.font_size as f32));

        let mut quads = Vec::new();
        for (line_index, line) in lines.iter().enumerate() {
            let x_offset = match text.options.align {
                TextAlign::Left => 0.0,
                TextAlign::Center => -line.width * 0.5,
                TextAlign::Right => -line.width,
            };
            let mut pen_x = text.position.0 + x_offset;
            let baseline_y = text.position.1 + line_index as f32 * line_height + ascent;
            for ch in line.text.chars() {
                let glyph = self.cached_glyph(&font_data, text.font.id(), text.font_size, ch);
                if let Some(rect) = glyph.rect {
                    let page = self.glyph_pages[glyph.page_index].texture();
                    quads.push(RenderQuad {
                        item,
                        texture: RenderTexture::GlyphAtlas {
                            page,
                            filter: TextureFilter::Linear,
                        },
                        source_rect: rect,
                        position: (
                            pen_x + glyph.xmin as f32,
                            baseline_y - glyph.ymin as f32 - glyph.height as f32,
                        ),
                        size: (glyph.width as f32, glyph.height as f32),
                        color_mod: text.color,
                    });
                }
                pen_x += glyph.advance_width;
            }
        }
        quads
    }

    fn cached_glyph(
        &mut self,
        font_data: &TtfFontData,
        font_id: u64,
        font_size: u32,
        ch: char,
    ) -> CachedGlyph {
        let key = GlyphKey {
            font_id,
            font_size,
            ch,
        };
        if let Some(glyph) = self.glyph_cache.get(&key) {
            return glyph.clone();
        }

        let (metrics, bitmap) = font_data.font().rasterize(ch, font_size as f32);
        let mut glyph = CachedGlyph {
            advance_width: metrics.advance_width,
            xmin: metrics.xmin,
            ymin: metrics.ymin,
            width: metrics.width as u32,
            height: metrics.height as u32,
            page_index: 0,
            rect: None,
        };

        if metrics.width > 0 && metrics.height > 0 && !bitmap.is_empty() {
            let (page_index, rect) =
                self.allocate_glyph(metrics.width as u32, metrics.height as u32);
            self.glyph_pages[page_index].write_alpha_rect(rect, &bitmap);
            glyph.page_index = page_index;
            glyph.rect = Some(rect);
        }

        self.glyph_cache.insert(key, glyph.clone());
        glyph
    }

    fn allocate_glyph(&mut self, width: u32, height: u32) -> (usize, AtlasRegionRect) {
        for (index, page) in self.glyph_pages.iter_mut().enumerate() {
            if let Some(rect) = page.allocate(width, height) {
                return (index, rect);
            }
        }

        let id = self.next_glyph_page_id;
        self.next_glyph_page_id += 1;
        let mut page = GlyphAtlasPage::new(id, GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);
        let rect = page
            .allocate(width, height)
            .expect("fresh glyph atlas page should fit first glyph");
        self.glyph_pages.push(page);
        (self.glyph_pages.len() - 1, rect)
    }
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

#[derive(Debug, Clone)]
struct Layer {
    config: LayerConfig,
}

#[derive(Debug, Clone)]
struct Sprite {
    source: SpriteSource,
    layer: LayerId,
    z: i32,
    position: (f32, f32),
    scale: f32,
    color_mod: Color,
    insertion_order: u64,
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
