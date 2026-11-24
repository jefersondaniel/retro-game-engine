//! Tints, colour transforms and blend weights: the fragment shader's colour
//! maths for the draws the fast paths do not cover.
//!
//! It turns a row of fetched texels into the premultiplied, source-scaled
//! colour the blend stage combines with the frame, following the general
//! program of `engine_gl::shader` step by step: desaturate, invert, multiply and
//! add, clamp, premultiply, scale. It works in `f32` a pixel at a time, which is
//! the reference to match and not a fast path; untinted draws never come here.

use engine_core::{AlphaMode, BlendMode, Color, ColorTransform};

/// A draw's colour maths when it is only "multiply by a colour, add a
/// colour", both within 0 to 1: a layer's tint, fade or flash, and a sprite's
/// own colour. That much is done in 8-bit integers by the blend loops
/// (`span::over_straight_tinted`), many times faster than `Shade`.
///
/// The multipliers are rounded to a byte, and the multiply and the blend each
/// round once, so a pixel can differ from `Shade`'s by up to 2 in 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tint {
    /// Multipliers for R, G, B and A, then the amounts added to R, G and B
    /// and an unused byte: the layout the NEON loop reads.
    pub bytes: [u8; 8],
}

impl Tint {
    /// `None` when the draw needs more than a multiply and an add: an
    /// inverted or desaturated colour, blend weights, or values outside 0 to 1.
    pub(crate) fn of(
        color_mod: Color,
        transform: ColorTransform,
        blend: BlendMode,
    ) -> Option<Self> {
        let add = transform.add_color();
        let values = [
            color_mod.r,
            color_mod.g,
            color_mod.b,
            color_mod.a,
            add.r,
            add.g,
            add.b,
        ];
        let simple = !transform.is_inverted()
            && transform.desaturate_amount() == 0.0
            && !matches!(blend, BlendMode::AlphaSrcDst { .. })
            && values.iter().all(|value| (0.0..=1.0).contains(value));
        simple.then(|| {
            let mut bytes = [0u8; 8];
            for (byte, value) in bytes.iter_mut().zip(values) {
                *byte = to_byte(value);
            }
            Self { bytes }
        })
    }
}

/// What one draw does to every texel it samples.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shade {
    multiply: [f32; 4],
    add: [f32; 3],
    invert: bool,
    desaturate: f32,
    weights: [f32; 3],
    premultiplied: bool,
    /// The blend's weight on the source colour and on its alpha (ADR 0059).
    scale: [f32; 2],
}

impl Shade {
    pub(crate) fn new(
        color_mod: Color,
        transform: ColorTransform,
        alpha: AlphaMode,
        blend: BlendMode,
    ) -> Self {
        let add = transform.add_color();
        let weights = transform.grayscale_weights();
        let scale = match blend {
            BlendMode::AlphaSrcDst { src, dst } => [src.get(), 1.0 - dst.get()],
            _ => [1.0, 1.0],
        };
        Self {
            multiply: [color_mod.r, color_mod.g, color_mod.b, color_mod.a],
            add: [add.r, add.g, add.b],
            invert: transform.is_inverted(),
            desaturate: transform.desaturate_amount().clamp(0.0, 1.0),
            weights: [weights.red(), weights.green(), weights.blue()],
            premultiplied: alpha == AlphaMode::Premultiplied,
            scale,
        }
    }

    /// Whether the draw leaves texels as they are: white, no transform, no
    /// blend weights. Such draws take the fast paths.
    pub(crate) fn is_plain(color_mod: Color, transform: ColorTransform, blend: BlendMode) -> bool {
        color_mod == Color::WHITE
            && transform.is_identity()
            && !matches!(blend, BlendMode::AlphaSrcDst { .. })
    }

    /// Replace each texel of `span` with its premultiplied, scaled colour.
    #[inline(never)]
    pub(crate) fn apply(&self, span: &mut [u8]) {
        for pixel in span.chunks_exact_mut(4) {
            let sampled = [
                pixel[0] as f32 / 255.0,
                pixel[1] as f32 / 255.0,
                pixel[2] as f32 / 255.0,
                pixel[3] as f32 / 255.0,
            ];
            let alpha_in = sampled[3];
            let luma = sampled[0] * self.weights[0]
                + sampled[1] * self.weights[1]
                + sampled[2] * self.weights[2];
            let mut rgb = [0.0f32; 3];
            for channel in 0..3 {
                let mut value = sampled[channel] + (luma - sampled[channel]) * self.desaturate;
                if self.invert {
                    value = if self.premultiplied { alpha_in } else { 1.0 } - value;
                }
                rgb[channel] = value;
            }
            let (colour, alpha) = if self.premultiplied {
                let tint_alpha = self.multiply[3].max(0.0);
                let alpha = alpha_in * tint_alpha;
                let gain = tint_alpha / alpha.max(1.0) * self.scale[0];
                let mut out = [0.0f32; 3];
                for channel in 0..3 {
                    let value = (rgb[channel] * self.multiply[channel]
                        + self.add[channel] * alpha_in)
                        .clamp(0.0, alpha_in);
                    out[channel] = value * gain;
                }
                (out, alpha.min(1.0) * self.scale[1])
            } else {
                let alpha = (alpha_in * self.multiply[3]).clamp(0.0, 1.0);
                let mut out = [0.0f32; 3];
                for channel in 0..3 {
                    let value =
                        (rgb[channel] * self.multiply[channel] + self.add[channel]).clamp(0.0, 1.0);
                    out[channel] = value * alpha * self.scale[0];
                }
                (out, alpha * self.scale[1])
            };
            pixel[0] = to_byte(colour[0]);
            pixel[1] = to_byte(colour[1]);
            pixel[2] = to_byte(colour[2]);
            pixel[3] = to_byte(alpha);
        }
    }
}

fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shade(
        color_mod: Color,
        transform: ColorTransform,
        alpha: AlphaMode,
        texel: [u8; 4],
    ) -> [u8; 4] {
        let mut span = texel;
        Shade::new(color_mod, transform, alpha, BlendMode::Alpha).apply(&mut span);
        span
    }

    #[test]
    fn a_plain_straight_texel_is_premultiplied() {
        let out = shade(
            Color::WHITE,
            ColorTransform::identity(),
            AlphaMode::Straight,
            [255, 128, 0, 128],
        );
        assert_eq!(out, [128, 64, 0, 128]);
    }

    #[test]
    fn a_plain_premultiplied_texel_is_kept() {
        let out = shade(
            Color::WHITE,
            ColorTransform::identity(),
            AlphaMode::Premultiplied,
            [100, 50, 0, 128],
        );
        assert_eq!(out, [100, 50, 0, 128]);
    }

    #[test]
    fn a_tint_multiplies_colour_and_alpha() {
        let out = shade(
            Color::rgba(1.0, 0.0, 0.5, 0.5),
            ColorTransform::identity(),
            AlphaMode::Straight,
            [255, 255, 255, 255],
        );
        assert_eq!(out, [128, 0, 64, 128]);
    }

    #[test]
    fn blend_weights_scale_colour_and_alpha_apart() {
        let mut span = [255, 255, 255, 255];
        let blend = BlendMode::alpha_src_dst(0.5, 0.25).unwrap();
        Shade::new(
            Color::WHITE,
            ColorTransform::identity(),
            AlphaMode::Straight,
            blend,
        )
        .apply(&mut span);
        assert_eq!(span, [128, 128, 128, 191]);
    }

    #[test]
    fn only_white_untransformed_unweighted_draws_are_plain() {
        let identity = ColorTransform::identity();
        assert!(Shade::is_plain(Color::WHITE, identity, BlendMode::Add));
        assert!(!Shade::is_plain(
            Color::rgba(1.0, 1.0, 1.0, 0.5),
            identity,
            BlendMode::Alpha
        ));
        assert!(!Shade::is_plain(
            Color::WHITE,
            identity,
            BlendMode::alpha_src_dst(1.0, 1.0).unwrap()
        ));
    }
}
