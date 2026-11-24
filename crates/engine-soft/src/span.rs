//! The pixel loops: one row of source pixels blended into one row of the frame.
//!
//! Every pixel is four bytes, R, G, B, A. The frame holds premultiplied colour,
//! as the GL targets do (ADR 0032). Each loop walks two contiguous byte rows and
//! does only 16-bit integer work per channel, with no branch per pixel: that is
//! the shape the compiler turns into NEON on the `thumbv7neon` targets, the only
//! way 32-bit ARM gets SIMD on stable Rust (ADR 0089). Keep it that way when
//! changing a loop, and check the machine code afterwards.
//!
//! The straight-alpha blend, the one nearly every sprite and glyph takes, is
//! also written in NEON assembly for 32-bit ARM (`span/neon.rs`), where the
//! compiler's version is three to five times slower. It handles whole blocks
//! of eight pixels and the loops here finish the row, so the two must give the
//! same bytes: the tests compare them, and only a run on an ARM machine
//! exercises the assembly. It is built for the `thumbv7neon-*` targets alone
//! (`build.rs` sets `engine_soft_neon`).
//!
//! The row functions are `#[inline(never)]`: one call a scanline costs nothing
//! next to the pixels, and a loop that stays its own function can be found in a
//! disassembly and in a profile.
//!
//! What belongs elsewhere: choosing texels (`source.rs`), tints and colour
//! transforms (`shade.rs`), which pixels a quad covers (`quad.rs`).

use crate::shade::Recolour;

#[cfg(engine_soft_neon)]
mod neon;

/// `round(t / 255)` for `t <= 255 * 255`, without a division.
#[inline(always)]
fn div255(t: u16) -> u8 {
    let t = t + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// How a premultiplied source row combines with the frame (the blend
/// functions of `engine_gl::lower_blend`). Alpha is `As + Ad·(1 − As)` for
/// every mode but `Replace`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Combine {
    /// `BlendMode::None`: the source replaces the frame.
    Replace,
    /// `Cs + Cd·(1 − As)`: `Alpha` and `AlphaSrcDst`.
    Over,
    /// `Cs + Cd`.
    Add,
    /// `Cd − Cs`.
    Subtract,
    /// `Cs·Cd + Cd·(1 − As)`.
    Multiply,
}

/// Fill a row with one pixel.
#[inline(never)]
pub(crate) fn fill(dst: &mut [u8], pixel: [u8; 4]) {
    for d in dst.chunks_exact_mut(4) {
        d.copy_from_slice(&pixel);
    }
}

/// Pixels handled together by the block loops: 64 bytes, a few NEON
/// registers' worth, small enough to stay in registers and on the stack.
const BLOCK: usize = 16 * 4;

/// For a block of straight-alpha pixels: each pixel's alpha repeated in all
/// four of its bytes, and the pixel with its alpha byte set to 255.
///
/// This is what lets the blend treat every byte alike. The compiler turns a
/// loop that handles the alpha byte differently into byte-by-byte moves in and
/// out of vector registers, several times slower than no vectors at all; these
/// are plain 32-bit shifts, multiplies and ORs, four pixels a register.
#[inline(always)]
fn spread_alpha(src: impl Iterator<Item = [u8; 4]>) -> ([u8; BLOCK], [u8; BLOCK]) {
    let mut alpha = [0u8; BLOCK];
    let mut colour = [0u8; BLOCK];
    let slots = alpha.chunks_exact_mut(4).zip(colour.chunks_exact_mut(4));
    for ((a, c), pixel) in slots.zip(src) {
        let pixel = u32::from_le_bytes(pixel);
        a.copy_from_slice(&((pixel >> 24) * 0x0101_0101).to_le_bytes());
        c.copy_from_slice(&(pixel | 0xff00_0000).to_le_bytes());
    }
    (alpha, colour)
}

/// `colour·alpha + dst·(1 − alpha)`, the same for every byte of the block.
#[inline(always)]
fn blend_block(dst: &mut [u8], colour: &[u8; BLOCK], alpha: &[u8; BLOCK]) {
    for ((d, &c), &a) in dst.iter_mut().zip(colour).zip(alpha) {
        let a = a as u16;
        *d = div255(c as u16 * a + *d as u16 * (255 - a));
    }
}

/// One pixel of `over_straight`, for the pixels left after the blocks.
#[inline(always)]
fn over_straight_pixel(d: &mut [u8], s: &[u8]) {
    let a = s[3] as u16;
    let keep = 255 - a;
    d[0] = div255(s[0] as u16 * a + d[0] as u16 * keep);
    d[1] = div255(s[1] as u16 * a + d[1] as u16 * keep);
    d[2] = div255(s[2] as u16 * a + d[2] as u16 * keep);
    d[3] = div255(255 * a + d[3] as u16 * keep);
}

fn pixel(bytes: &[u8]) -> [u8; 4] {
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

/// Straight-alpha source over the frame: `S·a + D·(1 − a)`. The untinted
/// `Alpha` draw of a straight image, which is most sprites and all text.
#[inline(never)]
pub(crate) fn over_straight(dst: &mut [u8], src: &[u8]) {
    assert_eq!(dst.len(), src.len());
    #[cfg(engine_soft_neon)]
    let (dst, src) = {
        let blocks = dst.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = dst.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        if blocks > 0 {
            // SAFETY: `head` is `blocks` whole blocks, and `src` is as long
            // as `dst`, so its first `head.len()` bytes are there to read.
            unsafe { neon::over_straight(head.as_mut_ptr(), src.as_ptr(), blocks) };
        }
        (tail, &src[head.len()..])
    };
    let mut frame = dst.chunks_exact_mut(BLOCK);
    let mut texels = src.chunks_exact(BLOCK);
    for (d, s) in (&mut frame).zip(&mut texels) {
        let (alpha, colour) = spread_alpha(s.chunks_exact(4).map(pixel));
        blend_block(d, &colour, &alpha);
    }
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        over_straight_pixel(d, s);
    }
}

/// `over_straight` with the source row read right to left: a 1:1 sprite
/// mirrored horizontally.
#[inline(never)]
pub(crate) fn over_straight_reversed(dst: &mut [u8], src: &[u8]) {
    assert_eq!(dst.len(), src.len());
    #[cfg(engine_soft_neon)]
    let (dst, src) = {
        let blocks = dst.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = dst.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        let rest = src.len() - head.len();
        if blocks > 0 {
            // SAFETY: `head` is `blocks` whole blocks, and the same number
            // of source bytes end at the end of `src`.
            unsafe {
                neon::over_straight_reversed(head.as_mut_ptr(), src.as_ptr_range().end, blocks)
            };
        }
        (tail, &src[..rest])
    };
    let mut frame = dst.chunks_exact_mut(BLOCK);
    let mut texels = src.rchunks_exact(BLOCK);
    for (d, s) in (&mut frame).zip(&mut texels) {
        let (alpha, colour) = spread_alpha(s.chunks_exact(4).rev().map(pixel));
        blend_block(d, &colour, &alpha);
    }
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4).rev()) {
        over_straight_pixel(d, s);
    }
}

/// One texel through a tint: each channel times its multiplier, colour
/// channels plus their addend.
#[inline(always)]
fn tinted(s: &[u8], tint: &[u8; 8]) -> [u8; 4] {
    [
        div255(s[0] as u16 * tint[0] as u16).saturating_add(tint[4]),
        div255(s[1] as u16 * tint[1] as u16).saturating_add(tint[5]),
        div255(s[2] as u16 * tint[2] as u16).saturating_add(tint[6]),
        div255(s[3] as u16 * tint[3] as u16),
    ]
}

/// `over_straight` of texels tinted first: see `shade::Tint`, whose `bytes`
/// `tint` is.
#[inline(never)]
pub(crate) fn over_straight_tinted(dst: &mut [u8], src: &[u8], tint: &[u8; 8]) {
    assert_eq!(dst.len(), src.len());
    #[cfg(engine_soft_neon)]
    let (dst, src) = {
        let blocks = dst.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = dst.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        if blocks > 0 {
            // SAFETY: `head` is `blocks` whole blocks, `src` is as long as
            // `dst`, and `tint` is eight bytes.
            unsafe {
                neon::over_straight_tinted(head.as_mut_ptr(), src.as_ptr(), blocks, tint.as_ptr())
            };
        }
        (tail, &src[head.len()..])
    };
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        over_straight_pixel(d, &tinted(s, tint));
    }
}

/// A premultiplied source row combined with the frame.
///
/// `clamp` says the row comes straight from a premultiplied texture: its
/// colour is then limited to its alpha as it is read, which is where the
/// shader does it. A row from the colour stage must not be: blend weights
/// scale colour and coverage apart (ADR 0059), so its colour may rightly
/// exceed its alpha, as with weights (1, 1), which add like `Add`. Sums
/// saturate, as a framebuffer write does.
#[inline(never)]
pub(crate) fn combine_premultiplied(dst: &mut [u8], src: &[u8], combine: Combine, clamp: bool) {
    assert_eq!(dst.len(), src.len());
    #[cfg(engine_soft_neon)]
    let (dst, src) = {
        let blocks = dst.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = dst.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        let (d, s) = (head.as_mut_ptr(), src.as_ptr());
        if blocks > 0 {
            // SAFETY: `head` is `blocks` whole blocks, `src` is as long as
            // `dst`, and a shared and an exclusive slice do not overlap.
            unsafe {
                match (combine, clamp) {
                    // A copy, which the loop below does as well as any.
                    (Combine::Replace, _) => return combine_rows(dst, src, combine, clamp),
                    (Combine::Over, false) => neon::combine_over(d, s, blocks),
                    (Combine::Over, true) => neon::combine_over_clamped(d, s, blocks),
                    (Combine::Add, false) => neon::combine_add(d, s, blocks),
                    (Combine::Add, true) => neon::combine_add_clamped(d, s, blocks),
                    (Combine::Subtract, false) => neon::combine_subtract(d, s, blocks),
                    (Combine::Subtract, true) => neon::combine_subtract_clamped(d, s, blocks),
                    (Combine::Multiply, false) => neon::combine_multiply(d, s, blocks),
                    (Combine::Multiply, true) => neon::combine_multiply_clamped(d, s, blocks),
                }
            }
        }
        (tail, &src[head.len()..])
    };
    combine_rows(dst, src, combine, clamp);
}

/// `combine_premultiplied` a pixel at a time: the whole row where there is no
/// NEON, the end of it where there is.
#[inline(always)]
fn combine_rows(dst: &mut [u8], src: &[u8], combine: Combine, clamp: bool) {
    if combine == Combine::Replace && !clamp {
        return dst.copy_from_slice(src);
    }
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = s[3];
        let keep = 255 - a;
        // The source colour, limited to its alpha when it comes from a texture.
        let colour = |value: u8| if clamp { value.min(a) } else { value };
        let kept = |d: u8| div255(d as u16 * keep as u16);
        let rgb: [u8; 3] = std::array::from_fn(|channel| {
            let (d, s) = (d[channel], colour(s[channel]));
            match combine {
                Combine::Replace => s,
                Combine::Over => s.saturating_add(kept(d)),
                Combine::Add => d.saturating_add(s),
                Combine::Subtract => d.saturating_sub(s),
                // Cs·Cd + Cd·(1 − As) = Cd·(Cs + 1 − As). The factor passes
                // one only where colour exceeds alpha, which no draw that
                // multiplies produces; it is held to one.
                Combine::Multiply => div255(d as u16 * s.saturating_add(keep) as u16),
            }
        });
        let alpha = match combine {
            Combine::Replace => a,
            _ => a.saturating_add(kept(d[3])),
        };
        d.copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
    }
}

/// A row of straight-alpha texels through a draw's colour stage
/// (`shade::Recolour`), into `dst` as premultiplied pixels ready to combine.
#[inline(never)]
pub(crate) fn recolour(dst: &mut [u8], src: &[u8], stage: &Recolour) {
    assert_eq!(dst.len(), src.len());
    // SAFETY: both slices are `dst.len()` bytes and do not overlap.
    unsafe { recolour_rows(dst.as_mut_ptr(), src.as_ptr(), dst.len() / 4, stage) }
}

/// `recolour` of a row onto itself.
#[inline(never)]
pub(crate) fn recolour_in_place(row: &mut [u8], stage: &Recolour) {
    // SAFETY: one slice, read and written a pixel (or a block) at a time,
    // each read before the write that replaces it.
    unsafe { recolour_rows(row.as_mut_ptr(), row.as_ptr(), row.len() / 4, stage) }
}

/// # Safety
/// `src` points to `pixels * 4` readable bytes and `dst` to as many writable
/// ones: the same bytes, or bytes that do not overlap them.
#[inline(always)]
unsafe fn recolour_rows(dst: *mut u8, src: *const u8, pixels: usize, stage: &Recolour) {
    #[cfg(engine_soft_neon)]
    let done = {
        let blocks = pixels / neon::BLOCK_PIXELS;
        if blocks > 0 {
            let words = stage.words.as_ptr();
            // SAFETY: the caller's guarantee, for the first `blocks` blocks.
            unsafe {
                if stage.desaturates {
                    neon::recolour_desaturated(dst, src, blocks, words);
                } else {
                    neon::recolour(dst, src, blocks, words);
                }
            }
        }
        blocks * neon::BLOCK_PIXELS
    };
    #[cfg(not(engine_soft_neon))]
    let done = 0;
    for index in done..pixels {
        // SAFETY: `index` is below `pixels`; the texel is read whole before
        // its place is written.
        unsafe {
            let texel = src.add(index * 4).cast::<[u8; 4]>().read_unaligned();
            dst.add(index * 4)
                .cast::<[u8; 4]>()
                .write_unaligned(stage.pixel(texel));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(byte: u8) -> f32 {
        byte as f32 / 255.0
    }

    fn close(actual: u8, expected: f32) -> bool {
        (actual as f32 - expected * 255.0).abs() <= 0.51
    }

    /// Every source and frame value against the real-number formula.
    #[test]
    fn over_straight_matches_the_blend_formula() {
        for a in 0..=255u8 {
            for s in (0..=255u8).step_by(5) {
                for d in (0..=255u8).step_by(15) {
                    let mut dst = [d, d, d, d];
                    over_straight(&mut dst, &[s, s, s, a]);
                    let alpha = unit(a);
                    let colour = unit(s) * alpha + unit(d) * (1.0 - alpha);
                    let coverage = alpha + unit(d) * (1.0 - alpha);
                    assert!(close(dst[0], colour), "s={s} a={a} d={d} got {}", dst[0]);
                    assert!(close(dst[3], coverage), "a={a} d={d} got {}", dst[3]);
                }
            }
        }
    }

    #[test]
    fn opaque_and_transparent_sources_are_exact() {
        let mut dst = [10, 20, 30, 40];
        over_straight(&mut dst, &[200, 100, 50, 255]);
        assert_eq!(dst, [200, 100, 50, 255]);
        let mut dst = [10, 20, 30, 40];
        over_straight(&mut dst, &[200, 100, 50, 0]);
        assert_eq!(dst, [10, 20, 30, 40]);
    }

    /// A row longer than a block, with a few pixels over: the block loop and
    /// the pixel loop must agree, forwards and mirrored.
    #[test]
    fn long_rows_match_the_single_pixel_blend() {
        let pixels = BLOCK / 4 * 2 + 3;
        let src: Vec<u8> = (0..pixels * 4).map(|i| (i * 37 % 256) as u8).collect();
        let frame: Vec<u8> = (0..pixels * 4).map(|i| (i * 91 % 256) as u8).collect();
        let mut expected = frame.clone();
        for (d, s) in expected.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            over_straight_pixel(d, s);
        }
        let mut blended = frame.clone();
        over_straight(&mut blended, &src);
        assert_eq!(blended, expected);

        let mirrored: Vec<u8> = src.chunks_exact(4).rev().flatten().copied().collect();
        let mut blended = frame.clone();
        over_straight_reversed(&mut blended, &mirrored);
        assert_eq!(blended, expected);
    }

    /// Runs of transparent, opaque and mixed pixels, at every offset within
    /// a block: the block loops' shortcuts must not change a byte.
    #[test]
    fn transparent_and_opaque_runs_match_the_single_pixel_blend() {
        for pixels in [1usize, 7, 8, 9, 31, 32, 33, 100] {
            for shift in 0..12usize {
                let alpha = |i: usize| match (i + shift) / 12 % 4 {
                    0 => 0u8,
                    1 => 255,
                    2 => (i * 53 % 256) as u8,
                    _ => 255,
                };
                let src: Vec<u8> = (0..pixels)
                    .flat_map(|i| [(i * 37) as u8, (i * 59) as u8, (i * 83) as u8, alpha(i)])
                    .collect();
                let frame: Vec<u8> = (0..pixels * 4).map(|i| (i * 91 % 256) as u8).collect();
                let mut expected = frame.clone();
                for (d, s) in expected.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    over_straight_pixel(d, s);
                }
                let mut blended = frame.clone();
                over_straight(&mut blended, &src);
                assert_eq!(blended, expected, "{pixels} pixels, shift {shift}");

                let mirrored: Vec<u8> = src.chunks_exact(4).rev().flatten().copied().collect();
                let mut blended = frame.clone();
                over_straight_reversed(&mut blended, &mirrored);
                assert_eq!(blended, expected, "{pixels} pixels mirrored, shift {shift}");
            }
        }
    }

    /// Rows long enough for the block loop, against one pixel at a time:
    /// tints that keep, zero and scale alpha, with and without an add.
    #[test]
    fn tinted_rows_match_the_single_pixel_blend() {
        for tint in [
            [255, 255, 255, 255, 0, 0, 0, 0],
            [255, 128, 0, 128, 0, 0, 0, 0],
            [77, 201, 13, 255, 30, 0, 250, 0],
            [0, 0, 0, 255, 255, 128, 1, 0],
            [200, 200, 200, 0, 9, 9, 9, 0],
        ] {
            for pixels in [1usize, 8, 9, 33, 100] {
                let alpha = |i: usize| match i / 10 % 4 {
                    0 => 0u8,
                    1 => 255,
                    _ => (i * 53 % 256) as u8,
                };
                let src: Vec<u8> = (0..pixels)
                    .flat_map(|i| [(i * 37) as u8, (i * 59) as u8, (i * 83) as u8, alpha(i)])
                    .collect();
                let frame: Vec<u8> = (0..pixels * 4).map(|i| (i * 91 % 256) as u8).collect();
                let mut expected = frame.clone();
                for (d, s) in expected.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    over_straight_pixel(d, &tinted(s, &tint));
                }
                let mut blended = frame.clone();
                over_straight_tinted(&mut blended, &src, &tint);
                assert_eq!(blended, expected, "{pixels} pixels, tint {tint:?}");
            }
        }
    }

    #[test]
    fn a_white_tint_is_the_untinted_blend() {
        let src: Vec<u8> = (0..400).map(|i| (i * 37 % 256) as u8).collect();
        let frame: Vec<u8> = (0..400).map(|i| (i * 91 % 256) as u8).collect();
        let (mut plain, mut white) = (frame.clone(), frame.clone());
        over_straight(&mut plain, &src);
        over_straight_tinted(&mut white, &src, &[255, 255, 255, 255, 0, 0, 0, 0]);
        assert_eq!(white, plain);
    }

    #[test]
    fn reversed_reads_the_source_right_to_left() {
        let src = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255];
        let mut forward = [0u8; 12];
        let mut reversed = [0u8; 12];
        over_straight(&mut forward, &src);
        over_straight_reversed(&mut reversed, &src);
        assert_eq!(&reversed[0..4], &forward[8..12]);
        assert_eq!(&reversed[8..12], &forward[0..4]);
    }

    #[test]
    fn premultiplied_modes_match_their_formulas() {
        for (combine, formula) in [
            (
                Combine::Over,
                (|s, d, a| s + d * (1.0 - a)) as fn(f32, f32, f32) -> f32,
            ),
            (Combine::Add, |s, d, _| (s + d).min(1.0)),
            (Combine::Subtract, |s, d, _| (d - s).max(0.0)),
            (Combine::Multiply, |s, d, a| s * d + d * (1.0 - a)),
        ] {
            for a in (0..=255u8).step_by(3) {
                for s in (0..=a).step_by(7) {
                    for d in (0..=255u8).step_by(17) {
                        let mut dst = [d, d, d, d];
                        combine_premultiplied(&mut dst, &[s, s, s, a], combine, true);
                        let expected = formula(unit(s), unit(d), unit(a));
                        assert!(
                            close(dst[0], expected),
                            "{combine:?} s={s} a={a} d={d} got {}",
                            dst[0]
                        );
                        assert!(close(dst[3], unit(a) + unit(d) * (1.0 - unit(a))));
                    }
                }
            }
        }
        let mut dst = [9, 9, 9, 9];
        combine_premultiplied(&mut dst, &[1, 2, 3, 4], Combine::Replace, false);
        assert_eq!(dst, [1, 2, 3, 4]);
    }

    /// Rows long enough for the block loops, with runs of transparent,
    /// opaque and mixed pixels and colours above their alpha, against the
    /// same blend a pixel at a time. On ARM this is the assembly against the
    /// portable loop; elsewhere it checks the loop against itself.
    #[test]
    fn premultiplied_rows_match_the_single_pixel_blend() {
        let modes = [
            Combine::Replace,
            Combine::Over,
            Combine::Add,
            Combine::Subtract,
            Combine::Multiply,
        ];
        for length in [1usize, 7, 8, 9, 16, 23, 64, 100] {
            let mut src = Vec::new();
            let mut frame = Vec::new();
            for index in 0..length as u32 {
                let alpha = match index / 8 % 4 {
                    0 => 0,
                    1 => 255,
                    _ => (index * 53 % 256) as u8,
                };
                // Blocks of nothing at all, and of colour with no alpha.
                let colour = if index / 8 % 8 == 4 {
                    0
                } else {
                    (index * 91 % 256) as u8
                };
                src.extend_from_slice(&[colour, colour / 2, 255 - colour, alpha]);
                frame.extend_from_slice(&[
                    (index * 29 % 256) as u8,
                    (index * 67 % 256) as u8,
                    200,
                    (index * 13 % 256) as u8,
                ]);
            }
            for combine in modes {
                for clamp in [false, true] {
                    let mut row = frame.clone();
                    combine_premultiplied(&mut row, &src, combine, clamp);
                    let mut expected = frame.clone();
                    let pixels = expected.chunks_exact_mut(4).zip(src.chunks_exact(4));
                    for (d, s) in pixels {
                        combine_rows(d, s, combine, clamp);
                    }
                    assert_eq!(row, expected, "{combine:?} clamp {clamp} length {length}");
                }
            }
        }
    }

    /// The colour stage over rows, with and without desaturation, in place
    /// and from one row to another, against `Recolour::pixel`.
    #[test]
    fn recoloured_rows_match_the_single_pixel_stage() {
        use engine_core::{AlphaMode, BlendMode, Color, ColorTransform};
        let stages = [
            (Color::WHITE, ColorTransform::identity(), BlendMode::Add),
            (
                Color::rgba(1.0, 0.5, 0.25, 0.8),
                ColorTransform::inverted().add(Color::rgb(0.1, -0.2, 0.9)),
                BlendMode::alpha_src_dst(0.75, 0.5).unwrap(),
            ),
            (
                Color::rgba(0.9, 1.0, 0.3, 1.0),
                ColorTransform::grayscale(0.6).add(Color::rgb(-0.5, 0.5, 0.0)),
                BlendMode::Alpha,
            ),
            (
                Color::WHITE,
                ColorTransform::grayscale(1.0).with_invert(),
                BlendMode::Multiply,
            ),
        ];
        for (color, transform, blend) in stages {
            let stage = Recolour::of(color, transform, AlphaMode::Straight, blend).unwrap();
            for length in [1usize, 7, 8, 9, 31, 64, 257] {
                let src: Vec<u8> = (0..length as u32 * 4)
                    .map(|index| (index * 97 + index / 4 * 13) as u8)
                    .collect();
                let expected: Vec<u8> = src
                    .chunks_exact(4)
                    .flat_map(|texel| stage.pixel(pixel(texel)))
                    .collect();
                let mut out = vec![0u8; src.len()];
                recolour(&mut out, &src, &stage);
                assert_eq!(out, expected, "{transform:?} length {length}");
                let mut row = src.clone();
                recolour_in_place(&mut row, &stage);
                assert_eq!(row, expected, "{transform:?} length {length}, in place");
            }
        }
    }

    #[test]
    fn fill_writes_whole_pixels() {
        let mut row = [0u8; 12];
        fill(&mut row, [1, 2, 3, 4]);
        assert_eq!(row, [1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
    }
}
