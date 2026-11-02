//! Sprite-facing renderer API and retained sprite state.
//!
//! This module owns `SpriteSource`, sprite initialization and mutation builders,
//! and the retained sprite transform state used by render extraction. Sprite sheet and
//! image handles stay engine-core data; backend texture objects remain in host
//! renderer crates.

use glam::{vec2, Vec2};

use crate::{Image, PaletteVariant, Transform2D};

use super::{BlendMode, Color, ColorTransform, ItemClip, LayerId, SpriteRegion, SpriteRegionRect};

#[derive(Debug, Clone, PartialEq)]
pub enum SpriteSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpriteInit {
    pub layer: LayerId,
    pub z: i32,
    pub position: Vec2,
    pub scale: Vec2,
    pub rotation: f32,
    pub origin: Vec2,
    pub local_transform: Transform2D,
    pub flip_h: bool,
    pub flip_v: bool,
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub blend: BlendMode,
    pub clip: Option<ItemClip>,
    /// Whether the item draws. A hidden item keeps its place in the draw
    /// order and costs nothing to draw; showing it draws it there again.
    pub visible: bool,
}

impl SpriteInit {
    pub fn new(layer: LayerId) -> Self {
        Self {
            layer,
            z: 0,
            position: Vec2::ZERO,
            scale: Vec2::ONE,
            rotation: 0.0,
            origin: Vec2::ZERO,
            local_transform: Transform2D::identity(),
            flip_h: false,
            flip_v: false,
            color_mod: Color::WHITE,
            color_transform: ColorTransform::identity(),
            blend: BlendMode::Alpha,
            clip: None,
            visible: true,
        }
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = z;
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = position;
        self
    }

    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Vec2::splat(scale);
        self
    }

    pub fn rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    pub fn origin(mut self, origin: Vec2) -> Self {
        self.origin = origin;
        self
    }

    /// An extra transform applied to the item's local coordinates after the
    /// origin offset and before scale, flips, rotation, and position: for
    /// example `Transform2D::skew` for a leaning shadow, or a first scale and
    /// flip stage under the item's own. Identity by default.
    pub fn local_transform(mut self, transform: Transform2D) -> Self {
        self.local_transform = transform;
        self
    }

    pub fn flip_h(mut self, flip_h: bool) -> Self {
        self.flip_h = flip_h;
        self
    }

    pub fn flip_v(mut self, flip_v: bool) -> Self {
        self.flip_v = flip_v;
        self
    }

    pub fn color_mod(mut self, color_mod: Color) -> Self {
        self.color_mod = color_mod;
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = color_transform;
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = ColorTransform::identity();
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = blend;
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(clip);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = None;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct SpriteMutation {
    pub(super) source: Option<SpriteSource>,
    pub(super) z: Option<i32>,
    pub(super) position: Option<Vec2>,
    pub(super) scale: Option<Vec2>,
    pub(super) rotation: Option<f32>,
    pub(super) origin: Option<Vec2>,
    pub(super) local_transform: Option<Transform2D>,
    pub(super) flip_h: Option<bool>,
    pub(super) flip_v: Option<bool>,
    pub(super) color_mod: Option<Color>,
    pub(super) color_transform: Option<ColorTransform>,
    pub(super) blend: Option<BlendMode>,
    pub(super) clip: Option<Option<ItemClip>>,
    pub(super) visible: Option<bool>,
}

impl SpriteMutation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn source(mut self, source: SpriteSource) -> Self {
        self.source = Some(source);
        self
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = Some(z);
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = Some(position);
        self
    }

    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Some(Vec2::splat(scale));
        self
    }

    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = Some(scale);
        self
    }

    pub fn rotation(mut self, radians: f32) -> Self {
        self.rotation = Some(radians);
        self
    }

    pub fn origin(mut self, origin: Vec2) -> Self {
        self.origin = Some(origin);
        self
    }

    /// An extra transform applied to the item's local coordinates after the
    /// origin offset and before scale, flips, rotation, and position: for
    /// example `Transform2D::skew` for a leaning shadow, or a first scale and
    /// flip stage under the item's own. Identity by default.
    pub fn local_transform(mut self, transform: Transform2D) -> Self {
        self.local_transform = Some(transform);
        self
    }

    pub fn flip_h(mut self, flip_h: bool) -> Self {
        self.flip_h = Some(flip_h);
        self
    }

    pub fn flip_v(mut self, flip_v: bool) -> Self {
        self.flip_v = Some(flip_v);
        self
    }

    pub fn color_mod(mut self, color: Color) -> Self {
        self.color_mod = Some(color);
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = Some(color_transform);
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = Some(ColorTransform::identity());
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = Some(blend);
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(Some(clip));
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = Some(visible);
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = Some(None);
        self
    }
}

#[derive(Debug, Clone)]
pub(super) struct Sprite {
    pub(super) source: SpriteSource,
    pub(super) layer: LayerId,
    pub(super) z: i32,
    pub(super) position: Vec2,
    pub(super) scale: Vec2,
    pub(super) rotation: f32,
    pub(super) origin: Vec2,
    pub(super) local_transform: Transform2D,
    pub(super) flip_h: bool,
    pub(super) flip_v: bool,
    pub(super) color_mod: Color,
    pub(super) color_transform: ColorTransform,
    pub(super) blend: BlendMode,
    pub(super) clip: Option<ItemClip>,
    pub(super) visible: bool,
    pub(super) insertion_order: u64,
}

impl Sprite {
    pub(super) fn from_init(source: SpriteSource, init: SpriteInit, insertion_order: u64) -> Self {
        Self {
            source,
            layer: init.layer,
            z: init.z,
            position: init.position,
            scale: init.scale,
            rotation: init.rotation,
            origin: init.origin,
            local_transform: init.local_transform,
            flip_h: init.flip_h,
            flip_v: init.flip_v,
            color_mod: init.color_mod,
            color_transform: init.color_transform,
            blend: init.blend,
            clip: init.clip,
            visible: init.visible,
            insertion_order,
        }
    }

    pub(super) fn effective_scale(&self) -> Vec2 {
        self.scale
            * vec2(
                if self.flip_h { -1.0 } else { 1.0 },
                if self.flip_v { -1.0 } else { 1.0 },
            )
    }
}

pub(super) fn sprite_local_transform(sprite: &Sprite) -> Transform2D {
    Transform2D::translation(sprite.position)
        * Transform2D::rotation(sprite.rotation)
        * Transform2D::scale(sprite.effective_scale())
        * sprite.local_transform
        * Transform2D::translation(-sprite.origin)
}

pub(super) fn sprite_quad_positions(
    sprite: &Sprite,
    source_rect: SpriteRegionRect,
    layer_transform: Transform2D,
) -> [Vec2; 4] {
    let local = sprite_local_transform(sprite);
    let transform = layer_transform * local;
    let w = source_rect.width as f32;
    let h = source_rect.height as f32;
    [
        transform.transform_point(vec2(0.0, 0.0)),
        transform.transform_point(vec2(w, 0.0)),
        transform.transform_point(vec2(0.0, h)),
        transform.transform_point(vec2(w, h)),
    ]
}
