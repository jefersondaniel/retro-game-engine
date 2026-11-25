//! Tints, colour transforms and blend weights: the fragment shader's colour
//! maths, three times over.
//!
//! The general program of `engine_gl::shader` turns a texel into the
//! premultiplied, source-scaled colour the blend stage combines with the
//! frame: desaturate, invert, multiply and add, clamp, premultiply, scale.
//!
//! - `Tint` is the commonest part of it (multiply and add, then an ordinary
//!   alpha blend) as eight bytes for a loop that blends as it goes.
//! - `Recolour` is all of it for straight-alpha textures, in 16-bit fixed
//!   point: every blend mode, blend weights, invert and desaturate. Its loop
//!   (`span::recolour`) writes the premultiplied row that the blend loops
//!   then combine with the frame.
//! - `Shade` is all of it in `f32`, a pixel at a time: the reference the other
//!   two are tested against, and what draws the cases they leave: colour
//!   effects on premultiplied textures, and values outside the usual ranges.
//!   It is slow, about 260 cycles a pixel on a Cortex-A7.

use engine_core::{AlphaMode, BlendMode, Color, ColorTransform};

/// A draw's colour maths when it is only "multiply by a colour, add a
/// colour", both within 0 to 1: a layer's tint, fade or flash, and a sprite's
/// own colour. That much is done in 8-bit integers by the blend loops
/// (`span::over_straight_tinted`), many times faster than `Shade`.
///
/// The multipliers and addends are rounded to a byte, and the multiply and
/// the blend each round once more, so a pixel can differ from `Shade`'s by up
/// to 3 in 255 (a whole-frame test holds it to that and has a colour that
/// reaches it). `Recolour` is within 1, in two passes over the row instead of
/// one; this loop is kept for the speed of the commonest effect.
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

/// 1.0 as a colour with six bits below the point: the scale `Recolour` works
/// in. A byte fills the 14 bits, which leaves a 16-bit lane room for a value
/// of -2 to 2, the range of a colour that has had a colour added to it.
const ONE: i16 = 255 << 6;

/// A draw's whole colour stage for a straight-alpha texture, as the 16-bit
/// numbers its loop multiplies and adds: desaturate, invert, multiply, add,
/// clamp, premultiply by alpha, scale by the blend's weights.
///
/// A texel `(c, a)` becomes, a colour channel at a time:
///
/// ```text
/// c = c + (luma − c)·desaturate          luma = r·wr + g·wg + b·wb
/// v = min(1, c·multiply + add)           multiply is negative when inverting,
///                                        and add then carries the inversion's 1
/// out = max(0, v) · a·alpha·source weight
/// out alpha = a·alpha·(1 − destination weight)
/// ```
///
/// Multipliers are Q15 (`vqrdmulh`, a rounding multiply that keeps the top 16
/// bits); colours carry six fractional bits. Every step rounds once at a
/// precision far below a 255th, so a result differs from `Shade`'s only when
/// the exact value is within a few hundredths of halfway between two bytes:
/// by at most 1 in 255, which the tests hold it to.
///
/// The layout is what the NEON loop loads; `words` must keep its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub(crate) struct Recolour {
    /// 0 to 2: the multiplier of R, G and B. 3: alpha's multiplier times the
    /// source weight. 4: alpha's multiplier times one less the destination
    /// weight. 5 to 7: the luma weights. 8: the desaturation. 9 to 11 unused.
    /// 12 to 14: the amount added to R, G and B. 15: `ONE`.
    pub words: [i16; 16],
    /// Whether word 8 is not zero: the loop without the luma is shorter.
    pub desaturates: bool,
}

impl Recolour {
    /// `None` when the draw is outside what the fixed-point loop holds: a
    /// premultiplied texture, a multiplier outside 0 to 1, or an added colour
    /// outside -1 to 1. Those are left to `Shade`.
    pub(crate) fn of(
        color_mod: Color,
        transform: ColorTransform,
        alpha: AlphaMode,
        blend: BlendMode,
    ) -> Option<Self> {
        let add = transform.add_color();
        let weights = transform.grayscale_weights();
        let weights = [weights.red(), weights.green(), weights.blue()];
        let multiply = [color_mod.r, color_mod.g, color_mod.b, color_mod.a];
        let unit = |value: &f32| (0.0..=1.0).contains(value);
        let fits = alpha == AlphaMode::Straight
            && multiply.iter().all(unit)
            && weights.iter().all(unit)
            && [add.r, add.g, add.b]
                .iter()
                .all(|value| (-1.0..=1.0).contains(value));
        if !fits {
            return None;
        }
        let [source, coverage] = match blend {
            BlendMode::AlphaSrcDst { src, dst } => [src.get(), 1.0 - dst.get()],
            _ => [1.0, 1.0],
        };
        // 1.0 does not fit Q15; the largest value that does is 3e-5 short of
        // it, which the six fractional bits absorb.
        let q15 = |value: f32| (value * 32768.0).round().clamp(-32767.0, 32767.0) as i16;
        let scaled = |value: f32| (value * ONE as f32).round() as i16;
        let desaturate = transform.desaturate_amount().clamp(0.0, 1.0);
        let mut words = [0i16; 16];
        for channel in 0..3 {
            let (factor, added) = (multiply[channel], [add.r, add.g, add.b][channel]);
            // (1 − c)·m + add = c·(−m) + (m + add)
            let (factor, added) = if transform.is_inverted() {
                (-factor, factor + added)
            } else {
                (factor, added)
            };
            words[channel] = q15(factor);
            words[5 + channel] = q15(weights[channel]);
            words[12 + channel] = scaled(added);
        }
        words[3] = q15(multiply[3] * source);
        words[4] = q15(multiply[3] * coverage);
        words[8] = q15(desaturate);
        words[15] = ONE;
        Some(Self {
            words,
            desaturates: desaturate > 0.0,
        })
    }

    /// One texel through the stage: the arithmetic of the NEON loop, lane for
    /// lane, so the two give the same bytes.
    #[inline(always)]
    pub(crate) fn pixel(&self, texel: [u8; 4]) -> [u8; 4] {
        let words = &self.words;
        // `vqrdmulh.s16`: the rounded high half of twice the product.
        let multiply = |a: i16, b: i16| {
            (((a as i32 * b as i32) * 2 + 0x8000) >> 16).clamp(-32768, 32767) as i16
        };
        // `vqrshrun.s16`: a rounding shift right, narrowed to an unsigned byte.
        let narrow = |value: i16, shift: u32| {
            ((value as i32 + (1 << (shift - 1))) >> shift).clamp(0, 255) as u8
        };
        let mut colour = [
            (texel[0] as i16) << 6,
            (texel[1] as i16) << 6,
            (texel[2] as i16) << 6,
        ];
        let alpha = texel[3] as i16;
        // Alpha as Q15: 128.5 a step puts 255 on 32767.
        let alpha_q15 = (alpha << 7) + (alpha >> 1);
        if self.desaturates {
            let luma = multiply(colour[0], words[5])
                .saturating_add(multiply(colour[1], words[6]))
                .saturating_add(multiply(colour[2], words[7]));
            for channel in &mut colour {
                let toward = multiply(luma.saturating_sub(*channel), words[8]);
                *channel = channel.wrapping_add(toward);
            }
        }
        let strength = multiply(alpha_q15, words[3]);
        let mut out = [0u8; 4];
        for channel in 0..3 {
            let value = multiply(colour[channel], words[channel])
                .saturating_add(words[12 + channel])
                .min(words[15]);
            out[channel] = narrow(multiply(value, strength), 6);
        }
        out[3] = narrow(multiply(alpha << 7, words[4]), 7);
        out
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
            self.stage(pixel, &self.multiply);
        }
    }

    /// `apply` with a colour of its own for each pixel, in place of the
    /// draw's: `colour(pixel)`. For a triangle whose corners differ in
    /// colour, a row at a time.
    #[inline(never)]
    pub(crate) fn apply_each(&self, span: &mut [u8], colour: &dyn Fn(usize) -> [f32; 4]) {
        for (index, pixel) in span.chunks_exact_mut(4).enumerate() {
            self.stage(pixel, &colour(index));
        }
    }

    /// One texel through the stage, multiplied by `multiply`.
    #[inline(always)]
    fn stage(&self, pixel: &mut [u8], multiply: &[f32; 4]) {
        {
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
                let tint_alpha = multiply[3].max(0.0);
                let alpha = alpha_in * tint_alpha;
                let gain = tint_alpha / alpha.max(1.0) * self.scale[0];
                let mut out = [0.0f32; 3];
                for channel in 0..3 {
                    let value = (rgb[channel] * multiply[channel] + self.add[channel] * alpha_in)
                        .clamp(0.0, alpha_in);
                    out[channel] = value * gain;
                }
                (out, alpha.min(1.0) * self.scale[1])
            } else {
                let alpha = (alpha_in * multiply[3]).clamp(0.0, 1.0);
                let mut out = [0.0f32; 3];
                for channel in 0..3 {
                    let value =
                        (rgb[channel] * multiply[channel] + self.add[channel]).clamp(0.0, 1.0);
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

    /// The row loops multiply in Q15 by an instruction that gives the wrong
    /// answer for one pair of numbers, the most negative one times itself
    /// (`span/wide.rs`). Every multiplier a stage holds stays clear of it.
    #[test]
    fn a_recolour_has_no_multiplier_of_the_one_value_that_would_differ() {
        let extremes = [-1.0f32, 0.0, 1.0];
        for multiply in [0.0f32, 1.0] {
            for &add in &extremes {
                for invert in [false, true] {
                    for desaturate in [0.0f32, 1.0] {
                        let mut transform =
                            ColorTransform::grayscale(desaturate).add(Color::rgb(add, add, add));
                        if invert {
                            transform = transform.with_invert();
                        }
                        let stage = Recolour::of(
                            Color::rgba(multiply, multiply, multiply, multiply),
                            transform,
                            AlphaMode::Straight,
                            BlendMode::alpha_src_dst(1.0, 0.0).unwrap(),
                        )
                        .expect("a stage that fits");
                        for word in &stage.words[..9] {
                            assert_ne!(*word, i16::MIN, "{stage:?}");
                        }
                    }
                }
            }
        }
    }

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

    /// The fixed-point stage against the floating-point one, over colours,
    /// transforms and weights that cover every step of it, and every alpha.
    #[test]
    fn recolour_is_within_one_of_the_reference() {
        let weights = [
            BlendMode::Alpha,
            BlendMode::Add,
            BlendMode::alpha_src_dst(1.0, 1.0).unwrap(),
            BlendMode::alpha_src_dst(0.5, 0.25).unwrap(),
            BlendMode::alpha_src_dst(0.3, 0.9).unwrap(),
        ];
        let colours = [
            Color::WHITE,
            Color::rgba(1.0, 0.8, 0.6, 0.9),
            Color::rgba(0.2, 0.0, 1.0, 0.35),
            Color::rgba(0.947, 0.947, 0.947, 0.947),
        ];
        let transforms = [
            ColorTransform::identity(),
            ColorTransform::inverted(),
            ColorTransform::grayscale(1.0),
            ColorTransform::grayscale(0.4).with_invert(),
            ColorTransform::flash(Color::rgb(0.3, 0.0, 1.0)),
            ColorTransform::grayscale(0.7).add(Color::rgb(-0.25, 0.1, 0.5)),
            ColorTransform::inverted().add(Color::rgb(-1.0, 1.0, 0.004)),
        ];
        let mut worst = 0;
        for blend in weights {
            for color in colours {
                for transform in transforms {
                    let recolour = Recolour::of(color, transform, AlphaMode::Straight, blend)
                        .expect("in range");
                    let reference = Shade::new(color, transform, AlphaMode::Straight, blend);
                    for a in 0..=255u8 {
                        for step in 0..32u32 {
                            let texel = [
                                (step * 37 + a as u32) as u8,
                                (step * 101) as u8,
                                255 - (step * 8) as u8,
                                a,
                            ];
                            let mut expected = texel;
                            reference.apply(&mut expected);
                            let actual = recolour.pixel(texel);
                            for channel in 0..4 {
                                let off = actual[channel].abs_diff(expected[channel]);
                                assert!(
                                    off <= 1,
                                    "{texel:?} {color:?} {transform:?} {blend:?}: \
                                     {actual:?} not {expected:?}"
                                );
                                worst = worst.max(off);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(worst, 1, "the bound is reached, not beaten by luck");
    }

    /// With nothing to do to the colour, the stage is the exact premultiply
    /// to within its one level, and fully opaque and fully transparent
    /// texels are exact.
    #[test]
    fn a_plain_recolour_premultiplies() {
        let plain = Recolour::of(
            Color::WHITE,
            ColorTransform::identity(),
            AlphaMode::Straight,
            BlendMode::Add,
        )
        .unwrap();
        assert!(!plain.desaturates);
        for c in 0..=255u8 {
            assert_eq!(plain.pixel([c, 255 - c, 7, 255]), [c, 255 - c, 7, 255]);
            assert_eq!(plain.pixel([c, 255 - c, 7, 0]), [0, 0, 0, 0]);
            for a in 0..=255u8 {
                let exact = ((c as u32 * a as u32) as f32 / 255.0).round() as u8;
                let out = plain.pixel([c, c, c, a]);
                assert!(
                    out[0].abs_diff(exact) <= 1 && out[3] == a,
                    "{c} {a}: {out:?}"
                );
            }
        }
    }

    #[test]
    fn recolour_leaves_what_it_cannot_hold() {
        let identity = ColorTransform::identity();
        let of = |color, transform, alpha| Recolour::of(color, transform, alpha, BlendMode::Alpha);
        assert!(of(Color::WHITE, identity, AlphaMode::Premultiplied).is_none());
        assert!(of(
            Color::rgba(1.5, 1.0, 1.0, 1.0),
            identity,
            AlphaMode::Straight
        )
        .is_none());
        assert!(of(
            Color::rgba(1.0, 1.0, 1.0, -0.1),
            identity,
            AlphaMode::Straight
        )
        .is_none());
        let bright = ColorTransform::flash(Color::rgb(1.5, 0.0, 0.0));
        assert!(of(Color::WHITE, bright, AlphaMode::Straight).is_none());
        assert!(of(
            Color::WHITE,
            ColorTransform::inverted(),
            AlphaMode::Straight
        )
        .is_some());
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
