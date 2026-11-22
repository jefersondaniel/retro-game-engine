//! The scenes the benchmark plans, built from the game-facing API only, with
//! images made in code.
//!
//! - `static`: ten layers of one sprite each, and nothing changes, like a
//!   menu.
//! - `busy`: shaped like a 2D fight scene as a generic engine sees it. Seven
//!   scrolling backgrounds of one large sprite each, a layer of animated
//!   palette-variant sprites, a foreground layer, three hidden layers, and a
//!   HUD of small atlas sprites and bitmap text in several blend modes and
//!   clips, where a timer and two bars change every frame.
//! - `busy-steady`: the same scene where, once warmed up, only the
//!   backgrounds scroll, which leaves the fixed per-frame cost without any
//!   rebuild.
//! - `churn`: the busy scene with no room for textures it does not draw, so
//!   the residency plan uploads, evicts and frees textures on most frames:
//!   each animated sprite's new frame uploads and its last one is evicted,
//!   and a sprite takes a new image every few frames while the old one is
//!   unloaded.
//! - `many-layers`: 80 layers of which most draw nothing, and three are
//!   rebuilt every frame (`many_layers.rs`); `many-layers-x4` has four times
//!   the layers that draw nothing, and `many-layers-mixed-filters` samples
//!   one atlas page two ways.
//!
//! `Scene::update` is the game's part of a frame. It allocates nothing,
//! except where the churn scene makes a new image.

mod many_layers;

use anyhow::Result;
use engine_core::host::RuntimeBuilder;
use engine_core::{
    uvec2, vec2, Atlas, BitmapFontData, BitmapFontMetrics, BitmapFontPageData, BitmapFontPageId,
    BitmapGlyph, BitmapGlyphRect, BlendMode, Color, Font, Image, ImageData, IndexedImageData,
    ItemClip, ItemId, LayerConfig, LayerId, MaskPolicy, Palette, PaletteVariant, Renderer,
    RendererConfig, SpriteInit, SpriteMutation, SpriteSource, TextInit, TextureBudget, Transform2D,
    ViewportConfig,
};

/// The logical viewport every scene draws into.
pub const LOGICAL_WIDTH: u32 = 320;
pub const LOGICAL_HEIGHT: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneKind {
    Static,
    Busy,
    BusySteady,
    Churn,
    ManyLayers,
    ManyLayersX4,
    ManyLayersMixedFilters,
}

impl SceneKind {
    pub fn name(self) -> &'static str {
        match self {
            SceneKind::Static => "static",
            SceneKind::Busy => "busy",
            SceneKind::BusySteady => "busy-steady",
            SceneKind::Churn => "churn",
            SceneKind::ManyLayers => "many-layers",
            SceneKind::ManyLayersX4 => "many-layers-x4",
            SceneKind::ManyLayersMixedFilters => "many-layers-mixed-filters",
        }
    }
}

/// How many layers a scene made, and how many of them are hidden, hold no
/// items, or draw nothing though visible: their items are hidden or
/// off-screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct LayerCount {
    pub total: usize,
    pub hidden: usize,
    pub without_items: usize,
    pub drawing_nothing: usize,
}

pub struct Scene {
    pub kind: SceneKind,
    pub renderer: Renderer,
    pub layers: LayerCount,
    /// Empty in the static scene, as are the fields below.
    backgrounds: Vec<LayerId>,
    animated: Vec<AnimatedSprite>,
    bars: Vec<ItemId>,
    timer: Option<ItemId>,
    /// The churn scene's sprite whose image is replaced, and that image.
    swapped: Option<SwappedSprite>,
    many_layers: Option<many_layers::ManyLayers>,
}

/// A sprite that shows a new image every `SWAP_PERIOD_FRAMES`, the old one
/// unloaded, so the residency plan deletes a freed texture.
struct SwappedSprite {
    item: ItemId,
    image: Image,
}

/// A palette sprite stepping through its frames, each a palette variant.
struct AnimatedSprite {
    item: ItemId,
    frames: Vec<PaletteVariant>,
}

impl Scene {
    pub fn build(kind: SceneKind) -> Result<Self> {
        let renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig {
            viewport: ViewportConfig::letterbox(uvec2(LOGICAL_WIDTH, LOGICAL_HEIGHT)),
            ..RendererConfig::default()
        })?;
        let mut scene = Self {
            kind,
            renderer,
            layers: LayerCount::default(),
            backgrounds: Vec::new(),
            animated: Vec::new(),
            bars: Vec::new(),
            timer: None,
            swapped: None,
            many_layers: None,
        };
        match kind {
            SceneKind::Static => scene.build_static()?,
            SceneKind::Busy | SceneKind::BusySteady => scene.build_busy()?,
            SceneKind::Churn => scene.build_churn()?,
            SceneKind::ManyLayers | SceneKind::ManyLayersX4 | SceneKind::ManyLayersMixedFilters => {
                let idle_scale = if kind == SceneKind::ManyLayersX4 {
                    4
                } else {
                    1
                };
                let atlas_filters = if kind == SceneKind::ManyLayersMixedFilters {
                    many_layers::AtlasFilters::Mixed
                } else {
                    many_layers::AtlasFilters::Nearest
                };
                scene.many_layers = Some(many_layers::ManyLayers::build(
                    &mut scene.renderer,
                    &mut scene.layers,
                    idle_scale,
                    atlas_filters,
                )?);
            }
        }
        Ok(scene)
    }

    /// The game's part of frame `frame`: what changes before it renders.
    /// `settled` stops the busy-steady scene's changes other than scrolling;
    /// before it settles it changes like the busy one, so that it has drawn,
    /// and keeps resident, the same textures.
    pub fn update(&mut self, frame: u64, settled: bool) -> Result<()> {
        if self.kind == SceneKind::Static {
            return Ok(());
        }
        if let Some(scene) = &mut self.many_layers {
            return scene.update(&mut self.renderer, frame, &mut self.layers);
        }
        for (index, &layer) in self.backgrounds.iter().enumerate() {
            self.renderer
                .set_layer_transform(layer, background_scroll(index, frame))?;
        }
        if self.kind == SceneKind::BusySteady && settled {
            return Ok(());
        }
        for (index, sprite) in self.animated.iter().enumerate() {
            let step = frame + index as u64;
            if step.is_multiple_of(ANIMATION_PERIOD_FRAMES) {
                let shown = (step / ANIMATION_PERIOD_FRAMES) as usize % sprite.frames.len();
                self.renderer.update_sprite(
                    sprite.item,
                    SpriteMutation::new()
                        .source(SpriteSource::PaletteVariant(sprite.frames[shown])),
                )?;
            }
        }
        for (index, &bar) in self.bars.iter().enumerate() {
            let fill = ((frame + index as u64 * 17) % BAR_STEPS) as f32 / BAR_STEPS as f32;
            self.renderer.update_sprite(
                bar,
                SpriteMutation::new().scale(vec2(BAR_MAX_SCALE * (1.0 - fill), 1.0)),
            )?;
        }
        if let Some(timer) = self.timer {
            let seconds = TIMER_START - (frame % TIMER_START);
            let digits = [b'0' + (seconds / 10) as u8, b'0' + (seconds % 10) as u8];
            let text = std::str::from_utf8(&digits).expect("ASCII digits");
            self.renderer.set_text(timer, text)?;
        }
        if let Some(swapped) = &mut self.swapped {
            if frame.is_multiple_of(SWAP_PERIOD_FRAMES) {
                let image = self.renderer.create_image(rgba_image(
                    SWAPPED_SIDE,
                    SWAPPED_SIDE,
                    frame as u32,
                )?)?;
                self.renderer.update_sprite(
                    swapped.item,
                    SpriteMutation::new().source(SpriteSource::Image(image)),
                )?;
                self.renderer.unload_image(swapped.image)?;
                swapped.image = image;
            }
        }
        Ok(())
    }

    fn layer(&mut self, priority: i32) -> Result<LayerId> {
        self.layers.total += 1;
        self.renderer.create_layer(LayerConfig { priority })
    }

    /// Ten layers, each one sprite of its own image.
    fn build_static(&mut self) -> Result<()> {
        const LAYERS: usize = 10;
        const SIDE: u32 = 64;
        for index in 0..LAYERS {
            let layer = self.layer(index as i32)?;
            let image = self
                .renderer
                .create_image(rgba_image(SIDE, SIDE, index as u32)?)?;
            self.renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer).position(vec2(index as f32 * 24.0, index as f32 * 16.0)),
            )?;
        }
        Ok(())
    }

    /// The busy scene, a sprite whose image is replaced, and a resident
    /// budget that keeps only what the frame draws.
    fn build_churn(&mut self) -> Result<()> {
        self.build_busy()?;
        let layer = self.layer(i32::MAX)?;
        let image = self
            .renderer
            .create_image(rgba_image(SWAPPED_SIDE, SWAPPED_SIDE, 600)?)?;
        let item = self.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(vec2(140.0, 120.0)),
        )?;
        self.swapped = Some(SwappedSprite { item, image });
        // Textures a frame draws are never evicted, so a budget of nothing
        // evicts every texture as soon as a frame stops drawing it.
        self.renderer.set_texture_budget(TextureBudget {
            resident_bytes: 0,
            ..self.renderer.texture_budget()
        });
        Ok(())
    }

    fn build_busy(&mut self) -> Result<()> {
        let mut priority = 0;
        let mut next_priority = || {
            priority += 1;
            priority
        };

        for index in 0..BACKGROUND_LAYERS {
            let layer = self.layer(next_priority())?;
            let image = self.renderer.create_image(rgba_image(
                BACKGROUND_WIDTH,
                BACKGROUND_HEIGHT,
                100 + index as u32,
            )?)?;
            self.renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer).position(vec2(0.0, index as f32 * 2.0)),
            )?;
            self.backgrounds.push(layer);
        }

        let hud_atlases = [self.renderer.create_atlas()?, self.renderer.create_atlas()?];
        let hud_images = [
            atlas_images(&mut self.renderer, hud_atlases[0], 16, 16, 200)?,
            atlas_images(&mut self.renderer, hud_atlases[1], 16, 8, 300)?,
        ];

        // Hidden layers: drawn by no frame, but their items exist.
        for layer_index in 0..HIDDEN_LAYERS {
            let layer = self.layer(next_priority())?;
            for index in 0..HIDDEN_SPRITES_PER_LAYER {
                self.renderer.create_sprite(
                    SpriteSource::Image(hud_images[0][index % HUD_IMAGES_PER_ATLAS]),
                    SpriteInit::new(layer)
                        .z(index as i32)
                        .position(vec2(index as f32 * 20.0, layer_index as f32 * 20.0)),
                )?;
            }
            self.renderer.set_layer_visible(layer, false)?;
            self.layers.hidden += 1;
        }

        self.build_animated_layer(next_priority())?;

        let foreground = self.layer(next_priority())?;
        for index in 0..FOREGROUND_SPRITES {
            let image = self
                .renderer
                .create_image(rgba_image(48, 48, 400 + index as u32)?)?;
            self.renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(foreground)
                    .z(index as i32)
                    .position(vec2(60.0 + index as f32 * 150.0, 180.0)),
            )?;
        }

        let hud = self.layer(next_priority())?;
        let font = self.renderer.create_bitmap_font(hud_font()?)?;
        self.build_hud(hud, &hud_images, font)
    }

    /// Two characters' worth of palette sprites: each steps through frames
    /// of its own indexed images, drawn with one of two palettes shared by
    /// all of them, so the variants share palette page rows.
    fn build_animated_layer(&mut self, priority: i32) -> Result<()> {
        let layer = self.layer(priority)?;
        let palettes = [palette(0)?, palette(1)?];
        let blends = [
            BlendMode::Alpha,
            BlendMode::alpha_src_dst_u8(255, 128),
            BlendMode::alpha_src_dst_u8(192, 64),
            BlendMode::alpha_src_dst_u8(128, 255),
            BlendMode::Add,
        ];
        for index in 0..ANIMATED_SPRITES {
            let mut frames = Vec::with_capacity(ANIMATION_FRAMES);
            for frame in 0..ANIMATION_FRAMES {
                let indexed = self.renderer.create_indexed_image(indexed_image(
                    ANIMATED_WIDTH,
                    ANIMATED_HEIGHT,
                    (index * ANIMATION_FRAMES + frame) as u32,
                )?)?;
                frames.push(self.renderer.palette_variant(
                    indexed,
                    palettes[index % palettes.len()].clone(),
                    MaskPolicy::Index0Transparent,
                )?);
            }
            let item = self.renderer.create_sprite(
                SpriteSource::PaletteVariant(frames[0]),
                SpriteInit::new(layer)
                    .z(index as i32)
                    .blend(blends[index % blends.len()])
                    .position(vec2(40.0 + index as f32 * 50.0, 90.0)),
            )?;
            self.animated.push(AnimatedSprite { item, frames });
        }
        Ok(())
    }

    /// The HUD, item by item in draw order. Neighbours that share a texture,
    /// a blend and a clip batch together, so the groups below make one
    /// batch each.
    fn build_hud(&mut self, layer: LayerId, images: &[Vec<Image>; 2], font: Font) -> Result<()> {
        let mut z = 0;
        for group in HUD_GROUPS {
            match group {
                HudGroup::Sprites {
                    atlas,
                    blend,
                    count,
                } => {
                    for index in 0..count {
                        z += 1;
                        let image = images[atlas][(z as usize) % HUD_IMAGES_PER_ATLAS];
                        self.renderer.create_sprite(
                            SpriteSource::Image(image),
                            SpriteInit::new(layer).z(z).blend(blend).position(vec2(
                                (z as f32 * 13.0) % (LOGICAL_WIDTH as f32 - 16.0),
                                4.0 + (index % 3) as f32 * 10.0,
                            )),
                        )?;
                    }
                }
                HudGroup::Clipped { atlas, clip, bar } => {
                    z += 1;
                    let x = 8.0 + clip as f32 * 78.0;
                    let item = self.renderer.create_sprite(
                        SpriteSource::Image(images[atlas][clip]),
                        SpriteInit::new(layer)
                            .z(z)
                            .position(vec2(x, 40.0))
                            .clip(ItemClip::screen_xywh(x, 40.0, 70.0, 8.0)?),
                    )?;
                    if bar {
                        self.bars.push(item);
                    }
                }
                HudGroup::Text { text, blend, timer } => {
                    z += 1;
                    let item = self.renderer.create_text(
                        TextInit::new(font, layer)
                            .text(text)
                            .font_size_px(GLYPH_SIDE)
                            .z(z)
                            .blend(blend)
                            .position(vec2((z as f32 * 7.0) % 200.0, 56.0)),
                    )?;
                    if timer {
                        self.timer = Some(item);
                    }
                }
            }
        }
        Ok(())
    }
}

const BACKGROUND_LAYERS: usize = 7;
const BACKGROUND_WIDTH: u32 = 512;
const BACKGROUND_HEIGHT: u32 = 256;
/// How far a background scrolls before it turns back: its width beyond the
/// view, so its sprite always covers the view and is never culled.
const BACKGROUND_SCROLL: f32 = (BACKGROUND_WIDTH - LOGICAL_WIDTH) as f32;
const HIDDEN_LAYERS: usize = 3;
const HIDDEN_SPRITES_PER_LAYER: usize = 6;
const FOREGROUND_SPRITES: usize = 2;
const ANIMATED_SPRITES: usize = 5;
/// Frames of each animated sprite, each its own indexed image: with the
/// other textures the scene keeps about 50 resident.
const ANIMATION_FRAMES: usize = 7;
const ANIMATED_WIDTH: u32 = 96;
const ANIMATED_HEIGHT: u32 = 128;
/// Each animated sprite shows a frame for this many frames, the five out of
/// step, so the layer changes on most frames.
const ANIMATION_PERIOD_FRAMES: u64 = 4;
const HUD_IMAGES_PER_ATLAS: usize = 12;
const BAR_STEPS: u64 = 60;
const BAR_MAX_SCALE: f32 = 4.0;
const TIMER_START: u64 = 99;
const GLYPH_SIDE: u32 = 8;
/// How often the churn scene's swapped sprite takes a new image, and its side.
const SWAP_PERIOD_FRAMES: u64 = 8;
const SWAPPED_SIDE: u32 = 32;

/// Background `index` scrolled for `frame`, the farther ones slower.
fn background_scroll(index: usize, frame: u64) -> Transform2D {
    let speed = 0.25 * (index + 1) as f32;
    let travel = (frame as f32 * speed) % (2.0 * BACKGROUND_SCROLL);
    let offset = if travel > BACKGROUND_SCROLL {
        2.0 * BACKGROUND_SCROLL - travel
    } else {
        travel
    };
    Transform2D::translation(vec2(-offset, 0.0))
}

/// A run of HUD items that make one batch.
#[derive(Clone, Copy)]
enum HudGroup {
    Sprites {
        atlas: usize,
        blend: BlendMode,
        count: usize,
    },
    /// One sprite clipped to a rectangle of its own; `bar` ones change
    /// width every frame.
    Clipped {
        atlas: usize,
        clip: usize,
        bar: bool,
    },
    /// Every glyph of a text is on one font page: digits on the first,
    /// capitals on the second, small letters on the third.
    Text {
        text: &'static str,
        blend: BlendMode,
        timer: bool,
    },
}

const fn sprites(atlas: usize, blend: BlendMode, count: usize) -> HudGroup {
    HudGroup::Sprites {
        atlas,
        blend,
        count,
    }
}

const ALPHA: BlendMode = BlendMode::Alpha;

/// 109 sprites and 40 glyphs in 17 batches.
const HUD_GROUPS: [HudGroup; 17] = [
    sprites(0, ALPHA, 24),
    sprites(0, BlendMode::alpha_src_dst_u8(128, 128), 8),
    sprites(1, ALPHA, 20),
    HudGroup::Clipped {
        atlas: 0,
        clip: 0,
        bar: true,
    },
    HudGroup::Clipped {
        atlas: 0,
        clip: 1,
        bar: true,
    },
    HudGroup::Clipped {
        atlas: 1,
        clip: 2,
        bar: false,
    },
    HudGroup::Clipped {
        atlas: 1,
        clip: 3,
        bar: false,
    },
    sprites(1, BlendMode::alpha_src_dst_u8(192, 64), 10),
    HudGroup::Text {
        text: "99",
        blend: ALPHA,
        timer: true,
    },
    sprites(0, ALPHA, 12),
    HudGroup::Text {
        text: "PLAYERNUMONE",
        blend: ALPHA,
        timer: false,
    },
    sprites(1, BlendMode::alpha_src_dst_u8(64, 192), 8),
    HudGroup::Text {
        text: "PLAYERNUMTWO",
        blend: ALPHA,
        timer: false,
    },
    sprites(0, BlendMode::alpha_src_dst_u8(255, 128), 8),
    HudGroup::Text {
        text: "combocounterxy",
        blend: BlendMode::alpha_src_dst_u8(128, 128),
        timer: false,
    },
    sprites(1, ALPHA, 8),
    sprites(0, BlendMode::alpha_src_dst_u8(192, 64), 7),
];

/// RGBA pixels in a pattern that differs with `seed`, half transparent.
fn rgba_image(width: u32, height: u32, seed: u32) -> Result<ImageData> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let value = (x ^ y).wrapping_add(seed.wrapping_mul(37)) as u8;
            let alpha = if (x / 8 + y / 8 + seed).is_multiple_of(2) {
                255
            } else {
                0
            };
            pixels.extend_from_slice(&[value, value.wrapping_mul(3), seed as u8, alpha]);
        }
    }
    ImageData::rgba8(width, height, pixels)
}

fn indexed_image(width: u32, height: u32, seed: u32) -> Result<IndexedImageData> {
    let indices = (0..width * height)
        .map(|texel| ((texel / 7 + seed) % 256) as u8)
        .collect();
    IndexedImageData::new(width, height, indices)
}

fn palette(seed: u32) -> Result<Palette> {
    let colors: Vec<Color> = (0..256u32)
        .map(|index| {
            let value = ((index * 7 + seed * 50) % 256) as f32 / 255.0;
            Color::rgba(value, 1.0 - value, value * 0.5, 1.0)
        })
        .collect();
    Palette::from_colors(colors)
}

fn atlas_images(
    renderer: &mut Renderer,
    atlas: Atlas,
    width: u32,
    height: u32,
    seed: u32,
) -> Result<Vec<Image>> {
    (0..HUD_IMAGES_PER_ATLAS as u32)
        .map(|index| renderer.create_image_in(atlas, rgba_image(width, height, seed + index)?))
        .collect()
}

/// A bitmap font of three pages: digits, capitals, small letters.
fn hud_font() -> Result<BitmapFontData> {
    const PAGE_WIDTH: u32 = 128;
    const PAGE_HEIGHT: u32 = 32;
    const GLYPHS_PER_ROW: u32 = PAGE_WIDTH / GLYPH_SIDE;
    let pages: [&[char]; 3] = [
        &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'],
        &[
            'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q',
            'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
        ],
        &[
            'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q',
            'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
        ],
    ];
    let mut builder =
        BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(GLYPH_SIDE))
            .default_advance_px(GLYPH_SIDE as f32)
            .space_advance_px(GLYPH_SIDE as f32);
    for (page_index, characters) in pages.iter().enumerate() {
        let page = BitmapFontPageId::new(page_index as u32);
        let pixels = rgba_image(PAGE_WIDTH, PAGE_HEIGHT, 500 + page_index as u32)?;
        builder = builder.page(BitmapFontPageData::rgba(
            page,
            uvec2(PAGE_WIDTH, PAGE_HEIGHT),
            pixels.pixels().to_vec(),
        )?);
        for (index, &character) in characters.iter().enumerate() {
            let index = index as u32;
            builder = builder.glyph(
                BitmapGlyph::new(character)
                    .page(page)
                    .source_rect(BitmapGlyphRect::xywh(
                        (index % GLYPHS_PER_ROW) * GLYPH_SIDE,
                        (index / GLYPHS_PER_ROW) * GLYPH_SIDE,
                        GLYPH_SIDE,
                        GLYPH_SIDE,
                    )?)
                    .advance_px(GLYPH_SIDE as f32),
            );
        }
    }
    builder.build()
}
