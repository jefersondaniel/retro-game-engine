//! Opaque grey pictures at one byte per texel.
//!
//! An RGBA8 texel whose red, green and blue are equal and whose alpha is 255
//! holds one byte of information. Where the GPU reads a one-byte texture as
//! that grey, opaque (`RendererBackendCaps::grey_textures`), the renderer keeps
//! such a picture's own texture so, in a quarter of the memory and losing
//! nothing. `texture_pixels.rs` holds the texels; these functions tell whether
//! they are grey, and turn them into one byte each and back.

use std::sync::Arc;

/// The fewest texels worth keeping at one byte each: a 128 by 128 picture,
/// which gives back 48 KiB. Smaller ones give back little, and a game makes
/// many of them, each of which would be looked through.
pub(crate) const FEWEST_GREY_TEXELS: usize = 128 * 128;

/// How many bytes `is_opaque_grey` looks at together: 64 texels.
const BLOCK_BYTES: usize = 64 * 4;

/// Whether every texel of `rgba` is opaque and grey. Looks at a block at a
/// time, which the compiler does with vector instructions, and stops at the
/// first with another texel, so a coloured picture is rarely read far.
pub(crate) fn is_opaque_grey(rgba: &[u8]) -> bool {
    let (blocks, rest) = rgba.as_chunks::<BLOCK_BYTES>();
    blocks.iter().all(|block| are_opaque_grey(block)) && are_opaque_grey(rest)
}

/// `is_opaque_grey` without stopping early.
fn are_opaque_grey(rgba: &[u8]) -> bool {
    let (texels, _) = rgba.as_chunks::<4>();
    let differing_bits = texels.iter().fold(0, |bits, &[red, green, blue, alpha]| {
        bits | (red ^ green) | (green ^ blue) | !alpha
    });
    differing_bits == 0
}

/// One byte per texel of the opaque grey `rgba`.
pub(crate) fn one_byte_each(rgba: &[u8]) -> Arc<[u8]> {
    let (texels, _) = rgba.as_chunks::<4>();
    texels.iter().map(|texel| texel[0]).collect()
}

/// `one_byte_each` within the buffer, which gives back the rest.
pub(crate) fn reduce_to_one_byte_each(rgba: &mut Vec<u8>) {
    let texels = rgba.len() / 4;
    for texel in 0..texels {
        rgba[texel] = rgba[texel * 4];
    }
    rgba.truncate(texels);
    rgba.shrink_to_fit();
}

/// The RGBA8 texels that `grey` holds at one byte each.
pub(crate) fn rgba8(grey: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(grey.len() * 4);
    for &level in grey {
        rgba.extend_from_slice(&[level, level, level, 255]);
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_texels_that_are_all_opaque_and_grey_are() {
        // Two whole blocks and part of one.
        let levels: Vec<u8> = (0..150).collect();
        let grey = rgba8(&levels);
        assert!(is_opaque_grey(&grey));
        for byte in 0..grey.len() {
            let mut other = grey.clone();
            other[byte] ^= 1;
            assert!(!is_opaque_grey(&other), "byte {byte}");
        }
    }

    #[test]
    fn one_byte_each_holds_every_level() {
        let levels: Vec<u8> = (0..=255).collect();
        let mut rgba = rgba8(&levels);
        assert_eq!(rgba[4..8], [1, 1, 1, 255]);
        assert_eq!(*one_byte_each(&rgba), levels[..]);
        reduce_to_one_byte_each(&mut rgba);
        assert_eq!(rgba, levels);
        assert!(rgba.capacity() < 4 * levels.len(), "the rest is given back");
    }
}
