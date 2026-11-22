//! The scene the kept-list tests change at random: a few layers, some
//! sharing a priority, sprites of images, of palette variants and of an
//! atlas whose images sample two ways, and bitmap text, each change made
//! the same way in every host's renderer.

use engine_core::host::RuntimeBuilder;
use engine_core::{
    uvec2, vec2, Atlas, AtlasConfig, BitmapFontData, BitmapFontMetrics, BitmapFontPageData,
    BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, Color, Font, Image, ImageData,
    IndexedImageData, ItemId, LayerClip, LayerColor, LayerConfig, LayerId, MaskPolicy, Palette,
    PaletteVariant, Renderer, RendererConfig, SpriteInit, SpriteMutation, SpriteSource, TextInit,
    TextureFilter, Transform2D, ViewportConfig,
};

pub(super) const VIEW: u32 = 128;
/// Items near the view stay this far inside it, and layers move less than
/// that, so that what a kept run culled against the view it was extracted
/// for is what a run extracted now culls.
pub(super) const MARGIN: f32 = 24.0;
/// How far right the far items are, and how far left a layer moves to show
/// them: more than a view and a half beyond anything near, so that items
/// are either in the view or culled from every view a layer can have
/// (culling keeps half a view around it, `extract/cull.rs`), and a layer
/// moving between the two places leaves the area its runs culled against.
pub(super) const FAR: f32 = 4.0 * VIEW as f32;
/// Logical viewport sides a frame may switch to; the physical output stays
/// `VIEW`.
pub(super) const VIEWPORT_SIDES: [u32; 3] = [VIEW, VIEW * 3 / 4, VIEW * 5 / 4];
/// Layer scales, which hosts apply on the GPU like a move. With the
/// viewports above, every near item still meets the area a layer culls
/// against (half a view around the view), whatever the layer's place.
pub(super) const SCALES: [f32; 3] = [1.0, 0.75, 1.25];
/// The side of the atlas's pages: the smallest, so that it grows taller
/// after a few images.
const ATLAS_PAGE_SIZE: u32 = AtlasConfig::SMALLEST_PAGE_SIZE;
/// Side of a layer clip.
pub(super) const CLIP_SIDE: f32 = 48.0;
/// Colors in the scene's palettes.
const PALETTE_COLORS: usize = 16;
pub(super) const LAYERS: usize = 9;
pub(super) const IMAGES: usize = 6;
pub(super) const FRAMES: usize = 160;
pub(super) const SEEDS: [u64; 6] = [1, 2, 3, 0x5eed, 0xdead_beef, 0x1234_5678_9abc];

/// A small generator, so a failing seed replays the same frames everywhere.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(super) fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    pub(super) fn position(&mut self) -> f32 {
        MARGIN + self.below((VIEW as f32 - 2.0 * MARGIN) as usize) as f32
    }

    /// A position across, now and then far to the right (`FAR`).
    pub(super) fn position_across(&mut self) -> f32 {
        let far = if self.chance(15) { FAR } else { 0.0 };
        self.position() + far
    }

    pub(super) fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Source {
    Image(usize),
    Variant(usize),
    /// An image in the scene's atlas.
    Atlas(usize),
}

/// What a `Change::ClipLayer` does to a layer's clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ClipKind {
    Clear,
    /// In layer space, moving with the layer.
    Layer,
    /// In screen space, which bakes the layer's transform into its runs.
    Screen,
}

/// The color effect of a `Change::ColorLayer`, besides its opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ColorEffect {
    Opacity,
    FadeTo,
    Add,
    Desaturate,
    Invert,
}

/// One change to a scene, made the same way in each host's renderer.
#[derive(Debug, Clone, Copy)]
pub(super) enum Change {
    ShowLayer {
        layer: usize,
        visible: bool,
    },
    ShowItem {
        item: usize,
        visible: bool,
    },
    CreateSprite {
        layer: usize,
        source: Source,
        z: i32,
        x: f32,
        y: f32,
    },
    CreateText {
        layer: usize,
        z: i32,
        x: f32,
        y: f32,
    },
    DestroyItem {
        item: usize,
    },
    MoveItem {
        item: usize,
        x: f32,
        y: f32,
    },
    SetZ {
        item: usize,
        z: i32,
    },
    SetSource {
        item: usize,
        source: Source,
    },
    SetText {
        item: usize,
        value: u64,
    },
    /// Place a layer at `x`, `y`, scaled by `scale`, or, when `far`, at
    /// `FAR` to the left of that, unscaled.
    MoveLayer {
        layer: usize,
        x: f32,
        y: f32,
        scale: f32,
        far: bool,
    },
    ColorLayer {
        layer: usize,
        opacity: f32,
        effect: ColorEffect,
    },
    ClipLayer {
        layer: usize,
        clip: ClipKind,
        x: f32,
        y: f32,
    },
    EmptyLayer {
        layer: usize,
    },
    /// Destroy the layer and make another in its place, with a priority
    /// that may move it in the draw order.
    RecreateLayer {
        layer: usize,
        priority: i32,
    },
    NewImage {
        seed: u32,
    },
    /// Add an image to the atlas, which grows its page now and then.
    NewAtlasImage {
        seed: u32,
        linear: bool,
    },
    /// Give a palette variant other colors, which moves it to another row.
    Repalette {
        variant: usize,
        shift: u32,
    },
    /// Unload an image, which takes the sprites showing it, and make a new
    /// one in its place.
    UnloadImage {
        image: usize,
        seed: u32,
    },
    /// Switch the logical viewport to `VIEWPORT_SIDES[side]`.
    Viewport {
        side: usize,
    },
}

/// What a host does with the frame after the changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum FrameEnd {
    Whole,
    /// The game asked for the last frame again: hosts build the frame and
    /// upload its geometry, but draw nothing of it, so its textures do not
    /// upload (ADR 0060).
    Repeated,
    /// The surface was unavailable: the host did not plan the frame at
    /// all, and the changes wait for the next one.
    Skipped,
    /// The context was lost before the frame.
    ContextLost,
    /// Every resident texture went before the frame, and the cache was not
    /// told: what evicting the textures of kept runs would do.
    ResidentsLost,
    /// The host stopped after listing the runs.
    ListedOnly,
    /// The host stopped after building the frame, applying nothing.
    NotApplied,
    /// The host applied the frame's geometry but none of its texture
    /// actions, as when uploads fail.
    TexturesNotApplied,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ItemKind {
    Sprite(Source),
    Text,
}

/// An item of the scene: its handle, its layer's index and what it shows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    id: ItemId,
    layer: usize,
    kind: ItemKind,
}

/// A scene in one renderer, its handles kept by index.
pub(super) struct World {
    pub(super) renderer: Renderer,
    pub(super) images: Vec<Image>,
    pub(super) variants: Vec<PaletteVariant>,
    pub(super) atlas: Atlas,
    pub(super) atlas_images: Vec<Image>,
    pub(super) font: Font,
    pub(super) layers: Vec<LayerId>,
    pub(super) items: Vec<Option<Placed>>,
}

impl World {
    pub(super) fn new() -> Self {
        let mut renderer = RuntimeBuilder::new()
            .expect("runtime")
            .take_renderer(RendererConfig {
                viewport: ViewportConfig::stretch(uvec2(VIEW, VIEW)),
                ..RendererConfig::default()
            })
            .expect("renderer");
        let images = (0..IMAGES as u32)
            .map(|seed| renderer.create_image(image(seed)).expect("image"))
            .collect();
        let palette = palette(0);
        let variants = (0..2u32)
            .map(|seed| {
                let indexed = renderer
                    .create_indexed_image(
                        IndexedImageData::new(
                            6,
                            4,
                            (0..24)
                                .map(|texel| ((texel + seed) % PALETTE_COLORS as u32) as u8)
                                .collect(),
                        )
                        .expect("indexed"),
                    )
                    .expect("indexed image");
                renderer
                    .palette_variant(indexed, palette.clone(), MaskPolicy::Index0Transparent)
                    .expect("variant")
            })
            .collect();
        let atlas = renderer
            .create_atlas_with(AtlasConfig {
                page_size: ATLAS_PAGE_SIZE,
            })
            .expect("atlas");
        // One page sampled two ways, which sets its sampler every frame.
        let atlas_images = [TextureFilter::Nearest, TextureFilter::Linear]
            .into_iter()
            .enumerate()
            .map(|(seed, filter)| {
                renderer
                    .create_image_in(atlas, atlas_image(seed as u32).with_filter(filter))
                    .expect("atlas image")
            })
            .collect();
        let font = renderer.create_bitmap_font(digit_font()).expect("font");
        let layers = (0..LAYERS)
            .map(|index| {
                renderer
                    .create_layer(LayerConfig {
                        // Some layers share a priority, so their runs interleave.
                        priority: (index / 2) as i32,
                    })
                    .expect("layer")
            })
            .collect();
        Self {
            renderer,
            images,
            variants,
            atlas,
            atlas_images,
            font,
            layers,
            items: Vec::new(),
        }
    }

    /// `source` with its index wrapped to the scene's handles.
    pub(super) fn resolve(&self, source: Source) -> Source {
        match source {
            Source::Image(index) => Source::Image(index % self.images.len()),
            Source::Variant(index) => Source::Variant(index % self.variants.len()),
            Source::Atlas(index) => Source::Atlas(index % self.atlas_images.len()),
        }
    }

    pub(super) fn source(&self, source: Source) -> SpriteSource {
        match self.resolve(source) {
            Source::Image(index) => SpriteSource::Image(self.images[index]),
            Source::Variant(index) => SpriteSource::PaletteVariant(self.variants[index]),
            Source::Atlas(index) => SpriteSource::Image(self.atlas_images[index]),
        }
    }

    pub(super) fn item(&self, item: usize) -> Option<Placed> {
        *self.items.get(item)?
    }

    pub(super) fn sprite(&self, item: usize) -> Option<ItemId> {
        self.item(item)
            .filter(|placed| matches!(placed.kind, ItemKind::Sprite(_)))
            .map(|placed| placed.id)
    }

    pub(super) fn text(&self, item: usize) -> Option<ItemId> {
        self.item(item)
            .filter(|placed| placed.kind == ItemKind::Text)
            .map(|placed| placed.id)
    }

    pub(super) fn change(&mut self, change: Change) {
        match change {
            Change::ShowLayer { layer, visible } => self
                .renderer
                .set_layer_visible(self.layers[layer], visible)
                .expect("show"),
            Change::ShowItem { item, visible } => match self.item(item) {
                Some(Placed {
                    id,
                    kind: ItemKind::Sprite(_),
                    ..
                }) => self
                    .renderer
                    .update_sprite(id, SpriteMutation::new().visible(visible))
                    .expect("show"),
                Some(Placed {
                    id,
                    kind: ItemKind::Text,
                    ..
                }) => self
                    .renderer
                    .update_text(id, engine_core::TextMutation::new().visible(visible))
                    .expect("show"),
                None => {}
            },
            Change::CreateSprite {
                layer,
                source,
                z,
                x,
                y,
            } => {
                let source = self.resolve(source);
                let id = self
                    .renderer
                    .create_sprite(
                        self.source(source),
                        SpriteInit::new(self.layers[layer])
                            .z(z)
                            .position(vec2(x, y)),
                    )
                    .expect("sprite");
                self.items.push(Some(Placed {
                    id,
                    layer,
                    kind: ItemKind::Sprite(source),
                }));
            }
            Change::CreateText { layer, z, x, y } => {
                let id = self
                    .renderer
                    .create_text(
                        TextInit::new(self.font, self.layers[layer])
                            .text("0123")
                            .font_size_px(8)
                            .z(z)
                            .position(vec2(x.min(VIEW as f32 - 2.0 * MARGIN), y)),
                    )
                    .expect("text");
                self.items.push(Some(Placed {
                    id,
                    layer,
                    kind: ItemKind::Text,
                }));
            }
            Change::DestroyItem { item } => {
                if let Some(placed) = self.item(item) {
                    self.renderer.destroy_item(placed.id).expect("destroy");
                    self.items[item] = None;
                }
            }
            Change::MoveItem { item, x, y } => {
                if let Some(id) = self.sprite(item) {
                    self.renderer
                        .update_sprite(id, SpriteMutation::new().position(vec2(x, y)))
                        .expect("move");
                }
            }
            Change::SetZ { item, z } => {
                if let Some(id) = self.sprite(item) {
                    self.renderer
                        .update_sprite(id, SpriteMutation::new().z(z))
                        .expect("z");
                }
            }
            Change::SetSource { item, source } => {
                if let Some(id) = self.sprite(item) {
                    let source = self.resolve(source);
                    self.renderer
                        .update_sprite(id, SpriteMutation::new().source(self.source(source)))
                        .expect("source");
                    if let Some(placed) = &mut self.items[item] {
                        placed.kind = ItemKind::Sprite(source);
                    }
                }
            }
            Change::SetText { item, value } => {
                if let Some(id) = self.text(item) {
                    self.renderer
                        .set_text(id, &format!("{:04}", value % 10_000))
                        .expect("text");
                }
            }
            Change::MoveLayer {
                layer,
                x,
                y,
                scale,
                far,
            } => {
                let transform = if far {
                    Transform2D::translation(vec2(x - FAR, y))
                } else {
                    Transform2D::translation(vec2(x, y)) * Transform2D::scale_uniform(scale)
                };
                self.renderer
                    .set_layer_transform(self.layers[layer], transform)
                    .expect("transform")
            }
            Change::ColorLayer {
                layer,
                opacity,
                effect,
            } => {
                let color = LayerColor::opacity(opacity);
                let color = match effect {
                    ColorEffect::Opacity => color,
                    ColorEffect::FadeTo => LayerColor::fade_to(Color::rgb(0.2, 0.4, 0.8), opacity),
                    ColorEffect::Add => color.add(Color::rgb(0.25, 0.0, 0.125)),
                    ColorEffect::Desaturate => color.desaturate(opacity),
                    ColorEffect::Invert => color.with_invert(),
                };
                self.renderer
                    .set_layer_color(self.layers[layer], color)
                    .expect("color")
            }
            Change::ClipLayer { layer, clip, x, y } => {
                let layer = self.layers[layer];
                match clip {
                    ClipKind::Clear => self.renderer.clear_layer_clip(layer),
                    ClipKind::Layer => self.renderer.set_layer_clip(
                        layer,
                        LayerClip::layer_xywh(x, y, CLIP_SIDE, CLIP_SIDE).expect("clip"),
                    ),
                    ClipKind::Screen => self.renderer.set_layer_clip(
                        layer,
                        LayerClip::screen_xywh(x, y, CLIP_SIDE, CLIP_SIDE).expect("clip"),
                    ),
                }
                .expect("clip")
            }
            Change::EmptyLayer { layer } => {
                for entry in &mut self.items {
                    if let Some(placed) = *entry {
                        if placed.layer == layer {
                            self.renderer.destroy_item(placed.id).expect("destroy");
                            *entry = None;
                        }
                    }
                }
            }
            Change::RecreateLayer { layer, priority } => {
                self.renderer
                    .destroy_layer(self.layers[layer])
                    .expect("destroy layer");
                for entry in &mut self.items {
                    if entry.is_some_and(|placed| placed.layer == layer) {
                        *entry = None;
                    }
                }
                self.layers[layer] = self
                    .renderer
                    .create_layer(LayerConfig { priority })
                    .expect("layer");
            }
            Change::NewImage { seed } => {
                let image = self.renderer.create_image(image(seed)).expect("image");
                self.images.push(image);
            }
            Change::NewAtlasImage { seed, linear } => {
                let filter = if linear {
                    TextureFilter::Linear
                } else {
                    TextureFilter::Nearest
                };
                let image = self
                    .renderer
                    .create_image_in(self.atlas, atlas_image(seed).with_filter(filter))
                    .expect("atlas image");
                self.atlas_images.push(image);
            }
            Change::Repalette { variant, shift } => {
                let variant = self.variants[variant % self.variants.len()];
                self.renderer
                    .update_palette_variant(variant, palette(shift))
                    .expect("palette");
            }
            Change::UnloadImage { image: index, seed } => {
                let index = index % self.images.len();
                self.renderer
                    .unload_image(self.images[index])
                    .expect("unload");
                // The renderer took the sprites that showed it.
                for entry in &mut self.items {
                    if entry
                        .is_some_and(|placed| placed.kind == ItemKind::Sprite(Source::Image(index)))
                    {
                        *entry = None;
                    }
                }
                self.images[index] = self.renderer.create_image(image(seed)).expect("image");
            }
            Change::Viewport { side } => self
                .renderer
                .set_logical_viewport(ViewportConfig::stretch(uvec2(
                    VIEWPORT_SIDES[side],
                    VIEWPORT_SIDES[side],
                )))
                .expect("viewport"),
        }
    }
}

/// A change picked at random for a scene of `items` items so far.
pub(super) fn random_change(random: &mut Random, items: usize) -> Change {
    let layer = random.below(LAYERS);
    let item = random.below(items.max(1));
    let pick_source = |random: &mut Random| match random.below(10) {
        0..=2 => Source::Variant(random.below(4)),
        3..=4 => Source::Atlas(random.below(8)),
        _ => Source::Image(random.below(IMAGES + 4)),
    };
    let seed = |random: &mut Random| 100 + random.below(1000) as u32;
    match random.below(120) {
        0..=11 => Change::ShowLayer {
            layer,
            visible: random.chance(60),
        },
        12..=19 => Change::ShowItem {
            item,
            visible: random.chance(60),
        },
        20..=34 => Change::CreateSprite {
            layer,
            source: pick_source(random),
            z: random.below(8) as i32,
            x: random.position_across(),
            y: random.position(),
        },
        35..=38 => Change::CreateText {
            layer,
            z: random.below(8) as i32,
            x: random.position(),
            y: random.position(),
        },
        39..=45 => Change::DestroyItem { item },
        46..=55 => Change::MoveItem {
            item,
            x: random.position_across(),
            y: random.position(),
        },
        56..=61 => Change::SetZ {
            item,
            z: random.below(8) as i32,
        },
        62..=67 => Change::SetSource {
            item,
            source: pick_source(random),
        },
        68..=71 => Change::SetText {
            item,
            value: random.next(),
        },
        72..=81 => Change::MoveLayer {
            layer,
            x: random.below(2 * MARGIN as usize) as f32 / 2.0 - MARGIN / 2.0,
            y: random.below(2 * MARGIN as usize) as f32 / 2.0 - MARGIN / 2.0,
            scale: if random.chance(70) {
                1.0
            } else {
                SCALES[random.below(SCALES.len())]
            },
            far: random.chance(20),
        },
        82..=88 => Change::ColorLayer {
            layer,
            opacity: random.below(5) as f32 / 4.0,
            effect: match random.below(10) {
                0 => ColorEffect::FadeTo,
                1 => ColorEffect::Add,
                2 => ColorEffect::Desaturate,
                3 => ColorEffect::Invert,
                _ => ColorEffect::Opacity,
            },
        },
        89..=91 => Change::EmptyLayer { layer },
        92..=95 => Change::RecreateLayer {
            layer,
            priority: random.below(LAYERS / 2 + 1) as i32,
        },
        96..=97 => Change::NewImage { seed: seed(random) },
        98..=103 => Change::ClipLayer {
            layer,
            clip: match random.below(3) {
                0 => ClipKind::Clear,
                1 => ClipKind::Layer,
                _ => ClipKind::Screen,
            },
            x: random.position() - CLIP_SIDE / 2.0,
            y: random.position() - CLIP_SIDE / 2.0,
        },
        104..=107 => Change::NewAtlasImage {
            seed: seed(random),
            linear: random.chance(50),
        },
        108..=111 => Change::Repalette {
            variant: random.below(4),
            shift: random.below(PALETTE_COLORS) as u32,
        },
        112..=114 => Change::UnloadImage {
            image: random.below(IMAGES + 4),
            seed: seed(random),
        },
        _ => Change::Viewport {
            side: random.below(VIEWPORT_SIDES.len()),
        },
    }
}

pub(super) fn random_frame_end(random: &mut Random) -> FrameEnd {
    match random.below(100) {
        0..=2 => FrameEnd::ContextLost,
        3 => FrameEnd::ResidentsLost,
        4..=6 => FrameEnd::ListedOnly,
        7..=9 => FrameEnd::NotApplied,
        10..=12 => FrameEnd::TexturesNotApplied,
        13..=17 => FrameEnd::Repeated,
        18..=20 => FrameEnd::Skipped,
        _ => FrameEnd::Whole,
    }
}

/// An RGBA image whose size and pixels follow `seed`.
pub(super) fn image(seed: u32) -> ImageData {
    let (width, height) = (4 + seed % 5, 3 + seed % 4);
    let pixels = (0..width * height)
        .flat_map(|texel| {
            let value = (texel * 31 + seed * 17) as u8;
            [value, value.wrapping_mul(3), seed as u8, 255]
        })
        .collect();
    ImageData::rgba8(width, height, pixels).expect("image")
}

/// A larger RGBA image for the atlas, so that a few of them fill a row of
/// its page and the page grows taller.
pub(super) fn atlas_image(seed: u32) -> ImageData {
    const WIDTH: u32 = 40;
    const HEIGHT: u32 = 20;
    let (width, height) = (WIDTH + seed % 24, HEIGHT + seed % 12);
    let pixels = (0..width * height)
        .flat_map(|texel| {
            let value = (texel * 13 + seed * 7) as u8;
            [seed as u8, value, value.wrapping_mul(5), 255]
        })
        .collect();
    ImageData::rgba8(width, height, pixels).expect("atlas image")
}

/// A palette of `PALETTE_COLORS` colors, rotated by `shift`.
pub(super) fn palette(shift: u32) -> Palette {
    Palette::from_colors(
        (0..PALETTE_COLORS as u32)
            .map(|index| {
                let index = (index + shift) % PALETTE_COLORS as u32;
                Color::rgba(index as f32 / PALETTE_COLORS as f32, 0.5, 0.25, 1.0)
            })
            .collect::<Vec<_>>(),
    )
    .expect("palette")
}

/// A bitmap font of one page of digits.
pub(super) fn digit_font() -> BitmapFontData {
    const SIDE: u32 = 8;
    let page = BitmapFontPageId::new(0);
    let pixels = (0..80 * SIDE)
        .flat_map(|texel| [texel as u8, 128, 255 - texel as u8, 255])
        .collect();
    let mut builder = BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(SIDE))
        .default_advance_px(SIDE as f32)
        .page(BitmapFontPageData::rgba(page, uvec2(80, SIDE), pixels).expect("page"));
    for (index, character) in ('0'..='9').enumerate() {
        builder = builder.glyph(
            BitmapGlyph::new(character)
                .page(page)
                .source_rect(
                    BitmapGlyphRect::xywh(index as u32 * SIDE, 0, SIDE, SIDE).expect("glyph rect"),
                )
                .advance_px(SIDE as f32),
        );
    }
    builder.build().expect("font")
}
