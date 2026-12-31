//! Texels on their way to the GPU: premultiplied, and edited when a draw
//! does what the GPU cannot.
//!
//! The GPU blends premultiplied colour (ADR 0032), and holding it that way
//! lets every blend mode run on the fixed blend stage and keeps linear
//! filtering free of the colour hidden in transparent texels.

use engine_core::{AlphaMode, ColorTransform, GrayscaleWeights};

pub(crate) const BYTES_PER_TEXEL: usize = 4;
/// A palette: 256 colours.
pub(crate) const PALETTE_BYTES: usize = 256 * BYTES_PER_TEXEL;

/// What a draw does to its texels that the fragment program cannot: mixing
/// the channels, and making them more opaque than they are, which stops at
/// full opacity for each texel on its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edit {
    desaturate: f32,
    weights: GrayscaleWeights,
    /// What alpha is multiplied by, 1 or more.
    opacity: f32,
}

/// `Edit` as a map key.
pub(crate) type EditKey = [u32; 5];

impl Edit {
    /// The edit a draw with this transform and tint alpha needs, if any.
    pub(crate) fn of(transform: ColorTransform, tint_alpha: f32) -> Option<Self> {
        let desaturate = transform.desaturate_amount();
        let opacity = tint_alpha.max(1.0);
        (desaturate != 0.0 || opacity != 1.0).then(|| Self {
            desaturate,
            weights: transform.grayscale_weights(),
            opacity,
        })
    }

    pub(crate) fn key(self) -> EditKey {
        [
            self.desaturate,
            self.weights.red(),
            self.weights.green(),
            self.weights.blue(),
            self.opacity,
        ]
        .map(f32::to_bits)
    }

    fn apply(self, [r, g, b, a]: [u8; 4], mode: AlphaMode) -> [u8; 4] {
        let luma = r as f32 * self.weights.red()
            + g as f32 * self.weights.green()
            + b as f32 * self.weights.blue();
        let alpha = (a as f32 * self.opacity).min(u8::MAX as f32);
        // Premultiplied colour grows with its alpha.
        let growth = match mode {
            AlphaMode::Premultiplied if a > 0 => alpha / a as f32,
            _ => 1.0,
        };
        // The desaturation mix is linear, so it gives the same colour before
        // or after the multiplication by alpha.
        let mix = |c: u8| {
            let c = c as f32;
            ((c + (luma - c) * self.desaturate) * growth + 0.5) as u8
        };
        [mix(r), mix(g), mix(b), (alpha + 0.5) as u8]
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
pub(crate) fn convert(source: &[u8], target: &mut [u8], alpha: AlphaMode, edit: Option<Edit>) {
    if alpha == AlphaMode::Premultiplied && edit.is_none() {
        target.copy_from_slice(source);
        return;
    }
    let texels = source.as_chunks::<BYTES_PER_TEXEL>().0;
    let out = target.as_chunks_mut::<BYTES_PER_TEXEL>().0;
    for (out, texel) in out.iter_mut().zip(texels) {
        let texel = match edit {
            Some(edit) => edit.apply(*texel, alpha),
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
        let edit = Edit::of(ColorTransform::grayscale(1.0), 1.0);
        let mut out = [0; 4];
        convert(&[200, 100, 50, 255], &mut out, AlphaMode::Straight, edit);
        assert!(out[0] == out[1] && out[1] == out[2] && out[3] == 255);
        assert!(Edit::of(ColorTransform::inverted(), 0.5).is_none());
    }

    /// ADR 0062: past full opacity a texel shows its own colour, no brighter.
    #[test]
    fn a_tint_alpha_above_one_stops_at_full_opacity() {
        let edit = Edit::of(ColorTransform::identity(), 2.0);
        let mut out = [0; 8];
        let straight = [64, 64, 64, 255, 200, 100, 0, 64];
        convert(&straight, &mut out, AlphaMode::Straight, edit);
        assert_eq!(out, [64, 64, 64, 255, 100, 50, 0, 128]);
        let premultiplied = [64, 64, 64, 255, 50, 25, 0, 64];
        convert(&premultiplied, &mut out, AlphaMode::Premultiplied, edit);
        assert_eq!(out, [64, 64, 64, 255, 100, 50, 0, 128]);
    }

    #[test]
    fn premultiplied_texels_are_copied() {
        let mut out = [0; 4];
        convert(&[10, 20, 30, 40], &mut out, AlphaMode::Premultiplied, None);
        assert_eq!(out, [10, 20, 30, 40]);
    }
}
