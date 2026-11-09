//! Shared renderer draw-state types and clip resolution helpers.
//!
//! This module owns game-facing blend/clip values plus backend-facing resolved
//! primitive state. Retained sprites, meshes, text, and host batchers import
//! these types so render-state defaults and conservative scissor semantics stay
//! consistent across drawable kinds and targets.

use glam::{vec2, UVec2, Vec2};

use crate::{Result, Transform2D};

/// How an item's color combines with what is already drawn (ADR 0032).
///
/// `S` is the item's color after the color transform, `a` its alpha
/// (texture alpha times `color_mod` alpha), and `D` the destination. Every
/// mode weights the source by `a`, so fully transparent texels leave the
/// destination unchanged in every mode: masked sprites never touch their
/// bounding rectangle. Results clamp to `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Replace: writes `S·a` and `a`, ignoring the destination.
    None,
    /// `S·a + D·(1 - a)`, standard transparency. The default.
    Alpha,
    /// `D + S·a`.
    Add,
    /// `D - S·a`.
    Subtract,
    /// `D·S` where opaque, blending toward `D` as `a` falls.
    Multiply,
    /// `S·src + D·dst` where opaque, blending toward `D` as `a` falls
    /// (ADR 0059). `(ONE, ONE)` equals `Add`, and `(1 - w, w)` is a
    /// translucent draw with weight `w` on the destination.
    AlphaSrcDst { src: BlendWeight, dst: BlendWeight },
}

impl BlendMode {
    /// [`BlendMode::AlphaSrcDst`] with source and destination weights in
    /// `0..=255` units (255 is 1.0).
    pub const fn alpha_src_dst_u8(src: u8, dst: u8) -> Self {
        Self::AlphaSrcDst {
            src: BlendWeight::from_u8(src),
            dst: BlendWeight::from_u8(dst),
        }
    }

    /// [`BlendMode::AlphaSrcDst`] with source and destination weights from
    /// `0.0` to `1.0`. Fails on a weight outside that range or not finite.
    pub fn alpha_src_dst(src: f32, dst: f32) -> Result<Self> {
        Ok(Self::AlphaSrcDst {
            src: BlendWeight::new(src)?,
            dst: BlendWeight::new(dst)?,
        })
    }
}

/// A weight of [`BlendMode::AlphaSrcDst`], from `0.0` to `1.0` (ADR 0059).
///
/// Weights are kept as given, so a format whose weights count in units
/// other than 255ths (for example 256ths) keeps its exact values: the
/// source is scaled in the shader at full float precision. Two weights are
/// equal, and hash alike, when they are the same number, so a blend mode
/// stays usable as a batching key.
#[derive(Debug, Clone, Copy)]
pub struct BlendWeight(f32);

impl BlendWeight {
    /// No weight: the term drops out.
    pub const ZERO: Self = Self(0.0);
    /// Full weight.
    pub const ONE: Self = Self(1.0);

    /// A weight from `0.0` to `1.0`. Fails on one outside that range or not
    /// finite.
    pub fn new(weight: f32) -> Result<Self> {
        if !(0.0..=1.0).contains(&weight) {
            anyhow::bail!("blend weight must be a finite number from 0.0 to 1.0, got {weight}");
        }
        // `-0.0` passes the range check; keep one zero so equal weights hash
        // alike.
        Ok(Self(weight + 0.0))
    }

    /// A weight in `0..=255` units, 255 being `1.0`.
    pub const fn from_u8(weight: u8) -> Self {
        Self(weight as f32 / 255.0)
    }

    /// The weight, from `0.0` to `1.0`.
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl PartialEq for BlendWeight {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for BlendWeight {}

impl std::hash::Hash for BlendWeight {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl Default for BlendMode {
    fn default() -> Self {
        Self::Alpha
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ClipRect {
    pub fn xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self> {
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            anyhow::bail!("clip rect coordinates and size must be finite");
        }
        if width <= 0.0 || height <= 0.0 {
            anyhow::bail!("clip rect width and height must be strictly positive");
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub(crate) fn corners(self) -> [Vec2; 4] {
        [
            vec2(self.x, self.y),
            vec2(self.x + self.width, self.y),
            vec2(self.x, self.y + self.height),
            vec2(self.x + self.width, self.y + self.height),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemClip {
    Local(ClipRect),
    Screen(ClipRect),
}

impl ItemClip {
    pub const fn local(rect: ClipRect) -> Self {
        Self::Local(rect)
    }

    pub fn local_xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self> {
        Ok(Self::local(ClipRect::xywh(x, y, width, height)?))
    }

    pub const fn screen(rect: ClipRect) -> Self {
        Self::Screen(rect)
    }

    pub fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self> {
        Ok(Self::screen(ClipRect::xywh(x, y, width, height)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayerClip {
    Layer(ClipRect),
    Screen(ClipRect),
}

impl LayerClip {
    pub const fn layer(rect: ClipRect) -> Self {
        Self::Layer(rect)
    }

    pub fn layer_xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self> {
        Ok(Self::layer(ClipRect::xywh(x, y, width, height)?))
    }

    pub const fn screen(rect: ClipRect) -> Self {
        Self::Screen(rect)
    }

    pub fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self> {
        Ok(Self::screen(ClipRect::xywh(x, y, width, height)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderClipRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl RenderClipRect {
    pub const fn right(self) -> i32 {
        self.x + self.width as i32
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height as i32
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > left && bottom > top).then_some(Self {
            x: left,
            y: top,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPrimitiveState {
    pub blend: BlendMode,
    pub clip: Option<RenderClipRect>,
}

impl Default for RenderPrimitiveState {
    fn default() -> Self {
        Self {
            blend: BlendMode::Alpha,
            clip: None,
        }
    }
}

pub(crate) fn resolve_layer_clip(
    clip: Option<LayerClip>,
    layer_transform: Transform2D,
    viewport: UVec2,
) -> Option<Option<RenderClipRect>> {
    let clip = clip?;
    let resolved = match clip {
        LayerClip::Layer(rect) => resolve_transformed_rect(rect, layer_transform, viewport),
        LayerClip::Screen(rect) => resolve_screen_rect(rect, viewport),
    };
    Some(resolved)
}

pub(crate) fn resolve_item_clip(
    clip: Option<ItemClip>,
    item_transform: Transform2D,
    viewport: UVec2,
) -> Option<Option<RenderClipRect>> {
    let clip = clip?;
    let resolved = match clip {
        ItemClip::Local(rect) => resolve_transformed_rect(rect, item_transform, viewport),
        ItemClip::Screen(rect) => resolve_screen_rect(rect, viewport),
    };
    Some(resolved)
}

pub(crate) fn resolve_transformed_rect(
    rect: ClipRect,
    transform: Transform2D,
    viewport: UVec2,
) -> Option<RenderClipRect> {
    let mut min = vec2(f32::INFINITY, f32::INFINITY);
    let mut max = vec2(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for corner in rect.corners() {
        let point = transform.transform_point(corner);
        min = min.min(point);
        max = max.max(point);
    }
    resolve_bounds(min, max, viewport)
}

fn resolve_screen_rect(rect: ClipRect, viewport: UVec2) -> Option<RenderClipRect> {
    resolve_bounds(
        vec2(rect.x, rect.y),
        vec2(rect.x + rect.width, rect.y + rect.height),
        viewport,
    )
}

fn resolve_bounds(min: Vec2, max: Vec2, viewport: UVec2) -> Option<RenderClipRect> {
    let left = (min.x.floor() as i32).clamp(0, viewport.x as i32);
    let top = (min.y.floor() as i32).clamp(0, viewport.y as i32);
    let right = (max.x.ceil() as i32).clamp(0, viewport.x as i32);
    let bottom = (max.y.ceil() as i32).clamp(0, viewport.y as i32);
    (right > left && bottom > top).then_some(RenderClipRect {
        x: left,
        y: top,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec2;

    #[test]
    fn clip_rect_validates_xywh() {
        assert!(ClipRect::xywh(0.0, 0.0, 1.0, 1.0).is_ok());
        assert!(ClipRect::xywh(0.0, 0.0, 0.0, 1.0).is_err());
        assert!(ClipRect::xywh(f32::NAN, 0.0, 1.0, 1.0).is_err());
    }

    #[test]
    fn clips_round_outward_and_clamp_to_viewport() {
        let rect = ClipRect::xywh(-2.2, 3.2, 9.5, 8.1).unwrap();
        assert_eq!(
            resolve_transformed_rect(rect, Transform2D::identity(), UVec2::new(6, 20)),
            Some(RenderClipRect {
                x: 0,
                y: 3,
                width: 6,
                height: 9,
            })
        );
    }

    #[test]
    fn transformed_clip_uses_conservative_aabb() {
        let rect = ClipRect::xywh(0.0, 0.0, 10.0, 10.0).unwrap();
        let transform = Transform2D::translation(vec2(20.0, 20.0))
            * Transform2D::rotation(std::f32::consts::FRAC_PI_4);
        let resolved = resolve_transformed_rect(rect, transform, UVec2::new(100, 100)).unwrap();
        assert!(resolved.width > 10);
        assert!(resolved.height > 10);
    }

    #[test]
    fn default_state_is_alpha_unclipped() {
        assert_eq!(RenderPrimitiveState::default().blend, BlendMode::Alpha);
        assert_eq!(RenderPrimitiveState::default().clip, None);
    }

    #[test]
    fn a_blend_weight_keeps_its_exact_value_and_compares_by_it() {
        let weight = BlendWeight::new(208.0 / 256.0).unwrap();
        assert_eq!(weight.get(), 0.8125, "a weight out of 256 stays exact");
        assert_ne!(
            weight,
            BlendWeight::from_u8(207),
            "207/255 is a different weight"
        );
        assert_eq!(BlendWeight::from_u8(255), BlendWeight::ONE);
        assert_eq!(
            BlendWeight::new(-0.0).unwrap(),
            BlendWeight::ZERO,
            "one zero"
        );
        let hash = |weight: BlendWeight| {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            BlendMode::AlphaSrcDst {
                src: weight,
                dst: weight,
            }
            .hash(&mut hasher);
            hasher.finish()
        };
        assert_eq!(
            hash(BlendWeight::new(-0.0).unwrap()),
            hash(BlendWeight::ZERO)
        );
    }

    #[test]
    fn a_blend_weight_outside_zero_to_one_is_refused() {
        for weight in [-0.5, 1.5, f32::NAN, f32::INFINITY] {
            assert!(BlendWeight::new(weight).is_err(), "{weight}");
        }
        assert!(BlendMode::alpha_src_dst(1.0, 2.0).is_err());
        assert_eq!(
            BlendMode::alpha_src_dst(1.0, 128.0 / 255.0).unwrap(),
            BlendMode::alpha_src_dst_u8(255, 128)
        );
    }
}
