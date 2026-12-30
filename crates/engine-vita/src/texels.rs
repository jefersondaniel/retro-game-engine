//! Texels on their way to the GPU: premultiplied, and desaturated when a
//! draw asks for that.
//!
//! The GPU blends premultiplied colour (ADR 0032), and holding it that way
//! lets every blend mode run on the fixed blend stage and keeps linear
//! filtering free of the colour hidden in transparent texels.

use engine_core::{AlphaMode, ColorTransform, GrayscaleWeights};

pub(crate) const BYTES_PER_TEXEL: usize = 4;
/// A palette: 256 colours.
pub(crate) const PALETTE_BYTES: usize = 256 * BYTES_PER_TEXEL;

/// The part of a colour transform the fragment program cannot do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Desaturate {
    amount: f32,
    weights: GrayscaleWeights,
}

/// `Desaturate` as a map key.
pub(crate) type DesaturateKey = [u32; 4];

impl Desaturate {
    /// `None` when the transform leaves saturation alone.
    pub(crate) fn of(transform: ColorTransform) -> Option<Self> {
        let amount = transform.desaturate_amount();
        (amount != 0.0).then(|| Self {
            amount,
            weights: transform.grayscale_weights(),
        })
    }

    pub(crate) fn key(self) -> DesaturateKey {
        [
            self.amount,
            self.weights.red(),
            self.weights.green(),
            self.weights.blue(),
        ]
        .map(f32::to_bits)
    }

    /// The mix is linear, so it gives the same colour before or after the
    /// multiplication by alpha.
    fn apply(self, [r, g, b, a]: [u8; 4]) -> [u8; 4] {
        let luma = r as f32 * self.weights.red()
            + g as f32 * self.weights.green()
            + b as f32 * self.weights.blue();
        let mix = |c: u8| {
            let c = c as f32;
            (c + (luma - c) * self.amount + 0.5) as u8
        };
        [mix(r), mix(g), mix(b), a]
    }
}

/// `color * alpha / 255`, rounded, for bytes.
fn scale(color: u8, alpha: u8) -> u8 {
    let product = color as u32 * alpha as u32 + 128;
    ((product + (product >> 8)) >> 8) as u8
}

fn premultiply([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    match a {
        255 => [r, g, b, a],
        0 => [0; 4],
        _ => [scale(r, a), scale(g, a), scale(b, a), a],
    }
}

/// Copy RGBA texels from `source` to `target` as the GPU wants them. Both
/// hold the same number.
pub(crate) fn convert(
    source: &[u8],
    target: &mut [u8],
    alpha: AlphaMode,
    desaturate: Option<Desaturate>,
) {
    if alpha == AlphaMode::Premultiplied && desaturate.is_none() {
        target.copy_from_slice(source);
        return;
    }
    let texels = source.as_chunks::<BYTES_PER_TEXEL>().0;
    let out = target.as_chunks_mut::<BYTES_PER_TEXEL>().0;
    for (out, texel) in out.iter_mut().zip(texels) {
        let texel = match desaturate {
            Some(desaturate) => desaturate.apply(*texel),
            None => *texel,
        };
        *out = match alpha {
            AlphaMode::Straight => premultiply(texel),
            AlphaMode::Premultiplied => texel,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplying_rounds_to_the_nearest_byte() {
        for alpha in 0..=255u8 {
            for color in 0..=255u8 {
                let exact = (color as f32 * alpha as f32 / 255.0).round() as u8;
                assert_eq!(premultiply([color, 0, 0, alpha])[0], exact);
            }
        }
    }

    #[test]
    fn full_desaturation_is_grey_and_keeps_alpha() {
        let desaturate = Desaturate::of(ColorTransform::grayscale(1.0));
        let mut out = [0; 4];
        convert(
            &[200, 100, 50, 255],
            &mut out,
            AlphaMode::Straight,
            desaturate,
        );
        assert!(out[0] == out[1] && out[1] == out[2] && out[3] == 255);
        assert!(Desaturate::of(ColorTransform::inverted()).is_none());
    }

    #[test]
    fn premultiplied_texels_are_copied() {
        let mut out = [0; 4];
        convert(&[10, 20, 30, 40], &mut out, AlphaMode::Premultiplied, None);
        assert_eq!(out, [10, 20, 30, 40]);
    }
}
