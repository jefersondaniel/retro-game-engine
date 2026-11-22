//! `many-layers`: a scene where most layers draw nothing, the shape a game
//! with many layers has between its busy moments, as a generic engine sees
//! it. Measured in such a game running in a browser on a 32-bit ARM TV stick,
//! a frame had about 80 runs, of which about 3 were rebuilt, and drew about 14
//! batches: most runs were hidden, empty or off-screen. This scene has 80
//! layers:
//!
//! - 40 hidden layers of one sprite each, every one with its own image;
//! - 12 layers whose items are all hidden;
//! - 3 layers with no items;
//! - 10 layers of two images whose sprites are all far off-screen, so culled,
//!   five of them moving a little every frame without leaving the area they
//!   were culled against;
//! - 12 visible layers that never change, six of palette sprites and six of
//!   image sprites, of which five scroll and two fade every frame;
//! - 3 layers rebuilt every frame: atlas sprites of which one moves, a line of
//!   bitmap text that changes, and palette sprites of the same image, of
//!   which one animates.
//!
//! `many-layers-x4` has four times the layers that draw nothing, 260 of
//! them, of which the same five move, and the same 15 that draw: what its
//! frames cost beyond `many-layers`' is what layers that draw nothing cost.
//! `many-layers-mixed-filters` samples every other atlas image linearly, so
//! that one atlas page is drawn with two filters and sets its sampler every
//! frame, as a game mixing smoothed and pixel sprites in an atlas does.
//!
//! For its first frames every layer shows and the off-screen sprites are in
//! view, so that their textures are drawn once and stay resident, as they
//! would after a game showed them; then the layers hide and the sprites move
//! away.

use anyhow::Result;
use engine_core::{
    uvec2, vec2, Atlas, BitmapFontData, BitmapFontMetrics, BitmapFontPageData, BitmapFontPageId,
    BitmapGlyph, BitmapGlyphRect, Image, ItemId, LayerColor, LayerConfig, LayerId, MaskPolicy,
    PaletteVariant, Renderer, SpriteInit, SpriteMutation, SpriteSource, TextInit, TextureFilter,
    Transform2D, Vec2,
};

use super::{indexed_image, palette, rgba_image, LayerCount, LOGICAL_WIDTH};

const HIDDEN_LAYERS: usize = 40;
const ITEMS_HIDDEN_LAYERS: usize = 12;
const ITEMS_PER_ITEMS_HIDDEN_LAYER: usize = 3;
const EMPTY_LAYERS: usize = 3;
const OFF_SCREEN_LAYERS: usize = 10;
/// The first off-screen layers move a little every frame.
const MOVING_OFF_SCREEN_LAYERS: usize = 5;
const SPRITES_PER_OFF_SCREEN_LAYER: usize = 3;
const IMAGES_PER_OFF_SCREEN_LAYER: usize = 2;
/// Far beyond the view and the half view on each side it is culled against.
const OFF_SCREEN_X: f32 = 4.0 * LOGICAL_WIDTH as f32;
/// How far a moving off-screen layer goes, well within its culling margin.
const OFF_SCREEN_WOBBLE: f32 = 4.0;
const STEADY_PALETTE_LAYERS: usize = 6;
const STEADY_IMAGE_LAYERS: usize = 6;
const SPRITES_PER_STEADY_IMAGE_LAYER: usize = 3;
/// The first steady layers scroll every frame, the next ones fade.
const SCROLLING_STEADY_LAYERS: usize = 5;
const FADING_STEADY_LAYERS: usize = 2;
const SCROLL_TRAVEL: f32 = 32.0;
const ATLAS_SPRITES: usize = 14;
const ATLAS_IMAGES: usize = 7;
const TEXT_CHARACTERS: usize = 12;
const ANIMATED_SPRITES: usize = 9;
const ANIMATION_FRAMES: usize = 6;
const SPRITE_SIDE: u32 = 32;
const GLYPH_SIDE: u32 = 8;
/// Frames every layer shows for at the start, inside the warm-up.
pub const SHOW_ALL_FRAMES: u64 = 20;

/// How the atlas layer's images are sampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasFilters {
    Nearest,
    /// Every other image linearly: one page sampled two ways.
    Mixed,
}

pub struct ManyLayers {
    hidden: Vec<LayerId>,
    off_screen: Vec<LayerId>,
    /// Each with the on-screen position it starts at.
    off_screen_sprites: Vec<(ItemId, Vec2)>,
    steady: Vec<LayerId>,
    atlas_sprites: Vec<ItemId>,
    text: ItemId,
    animated: ItemId,
    animation: Vec<PaletteVariant>,
}

impl ManyLayers {
    /// The scene, with `idle_scale` times the layers that draw nothing.
    pub fn build(
        renderer: &mut Renderer,
        layers: &mut LayerCount,
        idle_scale: usize,
        atlas_filters: AtlasFilters,
    ) -> Result<Self> {
        let mut priority = 0;
        let palettes = [palette(0)?, palette(1)?];

        // Steady layers draw first, the backdrop.
        let mut steady = Vec::new();
        for index in 0..STEADY_PALETTE_LAYERS {
            let id = new_layer(renderer, &mut priority, layers)?;
            let indexed =
                renderer.create_indexed_image(indexed_image(64, 64, 700 + index as u32)?)?;
            let variant = renderer.palette_variant(
                indexed,
                palettes[index % palettes.len()].clone(),
                MaskPolicy::Index0Transparent,
            )?;
            renderer.create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(id).position(vec2(index as f32 * 48.0, 20.0)),
            )?;
            steady.push(id);
        }
        for index in 0..STEADY_IMAGE_LAYERS {
            let id = new_layer(renderer, &mut priority, layers)?;
            let image =
                renderer.create_image(rgba_image(SPRITE_SIDE, SPRITE_SIDE, 800 + index as u32)?)?;
            for sprite in 0..SPRITES_PER_STEADY_IMAGE_LAYER {
                renderer.create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(id).z(sprite as i32).position(vec2(
                        sprite as f32 * 100.0 + index as f32 * 8.0,
                        100.0 + index as f32 * 10.0,
                    )),
                )?;
            }
            steady.push(id);
        }

        let mut hidden = Vec::new();
        for index in 0..HIDDEN_LAYERS * idle_scale {
            let id = new_layer(renderer, &mut priority, layers)?;
            let image =
                renderer.create_image(rgba_image(SPRITE_SIDE, SPRITE_SIDE, 900 + index as u32)?)?;
            renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(id)
                    .position(vec2((index % 8) as f32 * 40.0, (index / 8) as f32 * 40.0)),
            )?;
            hidden.push(id);
        }

        let shared = renderer.create_image(rgba_image(SPRITE_SIDE, SPRITE_SIDE, 1000)?)?;
        for _ in 0..ITEMS_HIDDEN_LAYERS * idle_scale {
            let id = new_layer(renderer, &mut priority, layers)?;
            for sprite in 0..ITEMS_PER_ITEMS_HIDDEN_LAYER {
                renderer.create_sprite(
                    SpriteSource::Image(shared),
                    SpriteInit::new(id)
                        .z(sprite as i32)
                        .position(vec2(sprite as f32 * 40.0, 60.0))
                        .visible(false),
                )?;
            }
            layers.drawing_nothing += 1;
        }
        for _ in 0..EMPTY_LAYERS * idle_scale {
            new_layer(renderer, &mut priority, layers)?;
            layers.without_items += 1;
        }

        let mut off_screen = Vec::new();
        let mut off_screen_sprites = Vec::new();
        for index in 0..OFF_SCREEN_LAYERS * idle_scale {
            let id = new_layer(renderer, &mut priority, layers)?;
            let mut images = Vec::new();
            for image in 0..IMAGES_PER_OFF_SCREEN_LAYER {
                images.push(renderer.create_image(rgba_image(
                    SPRITE_SIDE,
                    SPRITE_SIDE,
                    1100 + (index * IMAGES_PER_OFF_SCREEN_LAYER + image) as u32,
                )?)?);
            }
            for sprite in 0..SPRITES_PER_OFF_SCREEN_LAYER {
                let position = vec2(sprite as f32 * 40.0, index as f32 * 20.0);
                let item = renderer.create_sprite(
                    SpriteSource::Image(images[sprite % images.len()]),
                    SpriteInit::new(id).z(sprite as i32).position(position),
                )?;
                off_screen_sprites.push((item, position));
            }
            off_screen.push(id);
            layers.drawing_nothing += 1;
        }

        // The three layers rebuilt every frame, on top.
        let atlas_layer = new_layer(renderer, &mut priority, layers)?;
        let atlas = renderer.create_atlas()?;
        let atlas_images = atlas_images(renderer, atlas, atlas_filters)?;
        let mut atlas_sprites = Vec::new();
        for index in 0..ATLAS_SPRITES {
            atlas_sprites.push(
                renderer.create_sprite(
                    SpriteSource::Image(atlas_images[index % ATLAS_IMAGES]),
                    SpriteInit::new(atlas_layer)
                        .z(index as i32)
                        .position(vec2(index as f32 * 20.0, 200.0)),
                )?,
            );
        }

        let text_layer = new_layer(renderer, &mut priority, layers)?;
        let font = renderer.create_bitmap_font(digit_font()?)?;
        let text = renderer.create_text(
            TextInit::new(font, text_layer)
                .text("000000000000")
                .font_size_px(GLYPH_SIDE)
                .position(vec2(8.0, 8.0)),
        )?;

        let animated_layer = new_layer(renderer, &mut priority, layers)?;
        let mut animation = Vec::new();
        for frame in 0..ANIMATION_FRAMES {
            let indexed =
                renderer.create_indexed_image(indexed_image(48, 64, 1200 + frame as u32)?)?;
            animation.push(renderer.palette_variant(
                indexed,
                palettes[0].clone(),
                MaskPolicy::Index0Transparent,
            )?);
        }
        let mut animated = None;
        for index in 0..ANIMATED_SPRITES {
            let item = renderer.create_sprite(
                SpriteSource::PaletteVariant(animation[0]),
                SpriteInit::new(animated_layer)
                    .z(index as i32)
                    .position(vec2(index as f32 * 30.0, 150.0)),
            )?;
            animated.get_or_insert(item);
        }

        Ok(Self {
            hidden,
            off_screen,
            off_screen_sprites,
            steady,
            atlas_sprites,
            text,
            animated: animated.expect("at least one animated sprite"),
            animation,
        })
    }

    /// The game's part of frame `frame`.
    pub fn update(
        &mut self,
        renderer: &mut Renderer,
        frame: u64,
        layers: &mut LayerCount,
    ) -> Result<()> {
        if frame == SHOW_ALL_FRAMES {
            for &layer in &self.hidden {
                renderer.set_layer_visible(layer, false)?;
            }
            layers.hidden = self.hidden.len();
            for &(item, position) in &self.off_screen_sprites {
                renderer.update_sprite(
                    item,
                    SpriteMutation::new().position(position + vec2(OFF_SCREEN_X, 0.0)),
                )?;
            }
        }
        if frame >= SHOW_ALL_FRAMES {
            for (index, &layer) in self.off_screen.iter().enumerate() {
                let wobble = if index < MOVING_OFF_SCREEN_LAYERS {
                    OFF_SCREEN_WOBBLE * wave(frame + index as u64)
                } else {
                    0.0
                };
                renderer.set_layer_transform(layer, Transform2D::translation(vec2(wobble, 0.0)))?;
            }
        }

        for (index, &layer) in self.steady.iter().enumerate() {
            if index < SCROLLING_STEADY_LAYERS {
                let offset = SCROLL_TRAVEL * wave(frame * (index as u64 + 1));
                renderer
                    .set_layer_transform(layer, Transform2D::translation(vec2(-offset, 0.0)))?;
            } else if index < SCROLLING_STEADY_LAYERS + FADING_STEADY_LAYERS {
                let opacity = 0.5 + 0.5 * wave(frame);
                renderer.set_layer_color(layer, LayerColor::opacity(opacity))?;
            }
        }

        let moving = self.atlas_sprites[frame as usize % self.atlas_sprites.len()];
        renderer.update_sprite(
            moving,
            SpriteMutation::new().position(vec2((frame % 300) as f32, 200.0 + wave(frame) * 8.0)),
        )?;

        let mut digits = [b'0'; TEXT_CHARACTERS];
        let mut value = frame;
        for digit in digits.iter_mut().rev() {
            *digit = b'0' + (value % 10) as u8;
            value /= 10;
        }
        renderer.set_text(
            self.text,
            std::str::from_utf8(&digits).expect("ASCII digits"),
        )?;

        let shown = self.animation[frame as usize % self.animation.len()];
        renderer.update_sprite(
            self.animated,
            SpriteMutation::new().source(SpriteSource::PaletteVariant(shown)),
        )?;
        Ok(())
    }
}

fn new_layer(
    renderer: &mut Renderer,
    priority: &mut i32,
    layers: &mut LayerCount,
) -> Result<LayerId> {
    *priority += 1;
    layers.total += 1;
    renderer.create_layer(LayerConfig {
        priority: *priority,
    })
}

/// A triangle wave between 0 and 1 over 64 frames.
fn wave(frame: u64) -> f32 {
    const PERIOD: u64 = 64;
    let phase = (frame % PERIOD) as f32 / PERIOD as f32;
    1.0 - (2.0 * phase - 1.0).abs()
}

fn atlas_images(
    renderer: &mut Renderer,
    atlas: Atlas,
    filters: AtlasFilters,
) -> Result<Vec<Image>> {
    (0..ATLAS_IMAGES as u32)
        .map(|index| {
            let filter = match filters {
                AtlasFilters::Mixed if index % 2 == 1 => TextureFilter::Linear,
                _ => TextureFilter::Nearest,
            };
            let image = rgba_image(16, 16, 1300 + index)?.with_filter(filter);
            renderer.create_image_in(atlas, image)
        })
        .collect()
}

/// A bitmap font of one page of digits.
fn digit_font() -> Result<BitmapFontData> {
    const PAGE_WIDTH: u32 = 128;
    const PAGE_HEIGHT: u32 = 8;
    let page = BitmapFontPageId::new(0);
    let pixels = rgba_image(PAGE_WIDTH, PAGE_HEIGHT, 1400)?;
    let mut builder =
        BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(GLYPH_SIDE))
            .default_advance_px(GLYPH_SIDE as f32)
            .space_advance_px(GLYPH_SIDE as f32)
            .page(BitmapFontPageData::rgba(
                page,
                uvec2(PAGE_WIDTH, PAGE_HEIGHT),
                pixels.pixels().to_vec(),
            )?);
    for (index, character) in ('0'..='9').enumerate() {
        builder = builder.glyph(
            BitmapGlyph::new(character)
                .page(page)
                .source_rect(BitmapGlyphRect::xywh(
                    index as u32 * GLYPH_SIDE,
                    0,
                    GLYPH_SIDE,
                    GLYPH_SIDE,
                )?)
                .advance_px(GLYPH_SIDE as f32),
        );
    }
    builder.build()
}
