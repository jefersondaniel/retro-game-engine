//! The row loops in the form compilers turn into vector code, for every
//! processor but 32-bit ARM, which has its own in assembly (`neon.rs`,
//! ADR 0093): x86-64, 64-bit ARM, WebAssembly (ADR 0097).
//!
//! No vector instruction is written here. Each loop takes a block of 16
//! pixels held in arrays of a fixed size and does the same arithmetic to
//! every element, with no branch a pixel and no element treated apart from
//! its neighbours, which is the shape LLVM's vectoriser recognises. Where a
//! pixel's alpha is treated unlike its colour, the difference is put in a
//! constant mask or pattern that repeats every four bytes, so the loop body
//! is still one expression for all 64 bytes. `levels.rs` compiles these
//! bodies once more for wider vectors where the processor has them.
//!
//! Whether a loop was in fact vectorised cannot be tested, only measured: a
//! compiler update can turn one scalar without changing a byte. `kernel_bench`
//! gives a number for each loop at each level; compare them after changing
//! a loop or the compiler, and read the disassembly when one moves.
//!
//! The bytes are those of the single-pixel functions in `span.rs` and
//! `shade.rs`, which stay the definition: these loops call them for the
//! pixels left after the last whole block, and the tests compare whole rows
//! with them at every length.

use super::{
    blend_block, combine_pixel, div255, multiplied, over_straight_pixel, pixel, spread_alpha,
    tinted, Combine,
};
use crate::shade::Recolour;

/// Pixels in a block, and its bytes.
pub(super) const PIXELS: usize = 16;
const BYTES: usize = PIXELS * 4;

/// 255 in each pixel's fourth byte: the bytes that are alpha.
const ALPHA: [u8; BYTES] = repeated([0, 0, 0, 255]);

/// `pixel` in every pixel of a block.
const fn repeated(pixel: [u8; 4]) -> [u8; BYTES] {
    let mut out = [0; BYTES];
    let mut index = 0;
    while index < BYTES {
        out[index] = pixel[index % 4];
        index += 1;
    }
    out
}

/// For a block of pixels: each pixel's alpha in all four of its bytes.
#[inline(always)]
fn alpha_of(block: &[u8; BYTES]) -> [u8; BYTES] {
    let mut alpha = [0u8; BYTES];
    for (a, pixel) in alpha.chunks_exact_mut(4).zip(block.chunks_exact(4)) {
        let pixel = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
        a.copy_from_slice(&((pixel >> 24) * 0x0101_0101).to_le_bytes());
    }
    alpha
}

/// `over_straight`: whole blocks, then a pixel at a time.
#[inline(always)]
pub(super) fn over_straight(dst: &mut [u8], src: &[u8]) {
    let mut frame = dst.chunks_exact_mut(BYTES);
    let mut texels = src.chunks_exact(BYTES);
    for (d, s) in (&mut frame).zip(&mut texels) {
        let (alpha, colour) = spread_alpha(s.chunks_exact(4).map(pixel));
        blend_block(d, &colour, &alpha);
    }
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        over_straight_pixel(d, s);
    }
}

/// `over_straight_reversed`: the source read from its end.
#[inline(always)]
pub(super) fn over_straight_reversed(dst: &mut [u8], src: &[u8]) {
    let mut frame = dst.chunks_exact_mut(BYTES);
    let mut texels = src.rchunks_exact(BYTES);
    for (d, s) in (&mut frame).zip(&mut texels) {
        let (alpha, colour) = spread_alpha(s.chunks_exact(4).rev().map(pixel));
        blend_block(d, &colour, &alpha);
    }
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4).rev()) {
        over_straight_pixel(d, s);
    }
}

/// `over_straight_tinted`. The tint is a multiplier and an addend for each
/// channel, so written out for a whole block it is the same two operations
/// on every byte.
///
/// Alpha is spread from the source block, where it is read in 32-bit words,
/// and scaled afterwards, and not read back out of the tinted block: a block
/// just written as bytes and read again as words goes through memory, and
/// the processor stalls on a read that straddles its own writes. Measured,
/// that was two thirds of this loop's time.
#[inline(always)]
pub(super) fn over_straight_tinted(dst: &mut [u8], src: &[u8], tint: &[u8; 8]) {
    let mut frame = dst.chunks_exact_mut(BYTES);
    let mut texels = src.chunks_exact(BYTES);
    // The patterns cost more to build than a few pixels do to blend.
    if frame.len() > 0 {
        let multiply = repeated([tint[0], tint[1], tint[2], 255]);
        let add = repeated([tint[4], tint[5], tint[6], 255]);
        for (d, s) in (&mut frame).zip(&mut texels) {
            let s: &[u8; BYTES] = s.try_into().expect("a whole block");
            let spread = alpha_of(s);
            let (mut alpha, mut colour) = ([0u8; BYTES], [0u8; BYTES]);
            for index in 0..BYTES {
                alpha[index] = div255(spread[index] as u16 * tint[3] as u16);
                // The fourth byte comes out 255, as the blend wants it:
                // whatever times 255, plus 255, held to a byte.
                colour[index] =
                    div255(s[index] as u16 * multiply[index] as u16).saturating_add(add[index]);
            }
            blend_block(d, &colour, &alpha);
        }
    }
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        over_straight_pixel(d, &tinted(s, tint));
    }
}

// `Combine` as numbers, to choose a loop at compile time.
const REPLACE: u8 = 0;
const OVER: u8 = 1;
const ADD: u8 = 2;
const SUBTRACT: u8 = 3;
const MULTIPLY: u8 = 4;

/// `combine_premultiplied`, the blend chosen once a row.
#[inline(always)]
pub(super) fn combine(dst: &mut [u8], src: &[u8], combine: Combine, clamp: bool) {
    match (combine, clamp) {
        (Combine::Replace, false) => dst.copy_from_slice(src),
        (Combine::Replace, true) => combine_as::<REPLACE, true>(dst, src),
        (Combine::Over, false) => combine_as::<OVER, false>(dst, src),
        (Combine::Over, true) => combine_as::<OVER, true>(dst, src),
        (Combine::Add, false) => combine_as::<ADD, false>(dst, src),
        (Combine::Add, true) => combine_as::<ADD, true>(dst, src),
        (Combine::Subtract, false) => combine_as::<SUBTRACT, false>(dst, src),
        (Combine::Subtract, true) => combine_as::<SUBTRACT, true>(dst, src),
        (Combine::Multiply, false) => combine_as::<MULTIPLY, false>(dst, src),
        (Combine::Multiply, true) => combine_as::<MULTIPLY, true>(dst, src),
    }
}

/// One blend's loop. `MODE` and `CLAMP` are constants here, so each
/// instance holds one blend's arithmetic and no test of which blend it is.
///
/// Alpha is `As + Ad·(1 − As)` for every blend but `Replace`, which is what
/// `Over` computes for a byte whose source is its own alpha. So `Over` and
/// `Replace` need nothing special for the alpha bytes, and the other three
/// compute both results for every byte and keep `Over`'s where `ALPHA` says.
#[inline(always)]
fn combine_as<const MODE: u8, const CLAMP: bool>(dst: &mut [u8], src: &[u8]) {
    let mut frame = dst.chunks_exact_mut(BYTES);
    let mut texels = src.chunks_exact(BYTES);
    for (d, s) in (&mut frame).zip(&mut texels) {
        let s: &[u8; BYTES] = s.try_into().expect("a whole block");
        let alpha = alpha_of(s);
        for index in 0..BYTES {
            let (a, under) = (alpha[index], d[index]);
            let keep = 255 - a;
            // The source colour, limited to its alpha when it comes from a
            // texture; the alpha byte is its own limit.
            let colour = if CLAMP { s[index].min(a) } else { s[index] };
            let kept = div255(under as u16 * keep as u16);
            let over = colour.saturating_add(kept);
            let mask = ALPHA[index];
            d[index] = match MODE {
                REPLACE => colour,
                OVER => over,
                ADD => under.saturating_add(colour) & !mask | a.saturating_add(kept) & mask,
                SUBTRACT => under.saturating_sub(colour) & !mask | a.saturating_add(kept) & mask,
                _ => {
                    div255(under as u16 * colour.saturating_add(keep) as u16) & !mask
                        | a.saturating_add(kept) & mask
                }
            };
        }
    }
    let combine = match MODE {
        REPLACE => Combine::Replace,
        OVER => Combine::Over,
        ADD => Combine::Add,
        SUBTRACT => Combine::Subtract,
        _ => Combine::Multiply,
    };
    let rest = frame.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        combine_pixel(d, s, combine, CLAMP);
    }
}

/// `multiply_premultiplied`: `dst` from `src`.
#[inline(always)]
pub(super) fn multiply_premultiplied(dst: &mut [u8], src: &[u8], by: [u8; 4]) {
    let mut out = dst.chunks_exact_mut(BYTES);
    let mut texels = src.chunks_exact(BYTES);
    if out.len() > 0 {
        let multiply = repeated([by[0], by[1], by[2], 255]);
        for (d, s) in (&mut out).zip(&mut texels) {
            let s: &[u8; BYTES] = s.try_into().expect("a whole block");
            d.copy_from_slice(&multiplied_block(s, &multiply, by[3]));
        }
    }
    let rest = out.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        d.copy_from_slice(&multiplied(pixel(s), by));
    }
}

/// `multiply_premultiplied` of a row onto itself.
#[inline(always)]
pub(super) fn multiply_premultiplied_in_place(row: &mut [u8], by: [u8; 4]) {
    let mut blocks = row.chunks_exact_mut(BYTES);
    if blocks.len() > 0 {
        let multiply = repeated([by[0], by[1], by[2], 255]);
        for block in &mut blocks {
            // Read whole before it is written.
            let texels: [u8; BYTES] = (&*block).try_into().expect("a whole block");
            block.copy_from_slice(&multiplied_block(&texels, &multiply, by[3]));
        }
    }
    for texel in blocks.into_remainder().chunks_exact_mut(4) {
        let through = multiplied(pixel(texel), by);
        texel.copy_from_slice(&through);
    }
}

/// `multiplied` for a block. A colour byte is scaled by its own multiplier,
/// limited to its pixel's alpha, then scaled by alpha's multiplier. With 255
/// for alpha's own multiplier in `multiply`, the alpha byte goes through the
/// same three steps and comes out as alpha scaled once.
#[inline(always)]
fn multiplied_block(texels: &[u8; BYTES], multiply: &[u8; BYTES], alpha_by: u8) -> [u8; BYTES] {
    let alpha = alpha_of(texels);
    let mut out = [0u8; BYTES];
    for (index, out) in out.iter_mut().enumerate() {
        let colour = div255(texels[index] as u16 * multiply[index] as u16).min(alpha[index]);
        *out = div255(colour as u16 * alpha_by as u16);
    }
    out
}

/// `recolour`: `dst` from `src`.
#[inline(always)]
pub(super) fn recolour(dst: &mut [u8], src: &[u8], stage: &Recolour) {
    match stage.desaturates {
        true => recolour_as::<true>(dst, src, stage),
        false => recolour_as::<false>(dst, src, stage),
    }
}

#[inline(always)]
fn recolour_as<const DESATURATE: bool>(dst: &mut [u8], src: &[u8], stage: &Recolour) {
    let mut out = dst.chunks_exact_mut(BYTES);
    let mut texels = src.chunks_exact(BYTES);
    for (d, s) in (&mut out).zip(&mut texels) {
        let s: &[u8; BYTES] = s.try_into().expect("a whole block");
        d.copy_from_slice(&recoloured_block::<DESATURATE>(s, &stage.words));
    }
    let rest = out.into_remainder().chunks_exact_mut(4);
    for (d, s) in rest.zip(texels.remainder().chunks_exact(4)) {
        d.copy_from_slice(&stage.pixel(pixel(s)));
    }
}

/// `recolour` of a row onto itself.
#[inline(always)]
pub(super) fn recolour_in_place(row: &mut [u8], stage: &Recolour) {
    match stage.desaturates {
        true => recolour_in_place_as::<true>(row, stage),
        false => recolour_in_place_as::<false>(row, stage),
    }
}

#[inline(always)]
fn recolour_in_place_as<const DESATURATE: bool>(row: &mut [u8], stage: &Recolour) {
    let mut blocks = row.chunks_exact_mut(BYTES);
    for block in &mut blocks {
        // Read whole before it is written.
        let texels: [u8; BYTES] = (&*block).try_into().expect("a whole block");
        block.copy_from_slice(&recoloured_block::<DESATURATE>(&texels, &stage.words));
    }
    for texel in blocks.into_remainder().chunks_exact_mut(4) {
        let through = stage.pixel(pixel(texel));
        texel.copy_from_slice(&through);
    }
}

/// The rounded high half of twice a product of Q15 numbers, which is NEON's
/// `vqrdmulh` and x86's `pmulhrsw` for every pair but −32768 × −32768. The
/// single-pixel function writes the same number another way and saturates
/// the one pair, which `Recolour::of` never produces: it holds every
/// multiplier within ±32767 (`a_recolour_has_no_multiplier_of_the_one_
/// value_that_would_differ` in `shade.rs`).
#[inline(always)]
fn q15(a: i16, b: i16) -> i16 {
    (((((a as i32) * (b as i32)) >> 14) + 1) >> 1) as i16
}

/// A rounding shift right, held to a byte: `vqrshrun`. The add saturates
/// where the single-pixel function widens; they part only above what a byte
/// holds, where both give 255.
#[inline(always)]
fn narrow<const SHIFT: u32>(value: i16) -> u8 {
    (value.saturating_add(1 << (SHIFT - 1)) >> SHIFT).clamp(0, 255) as u8
}

/// `Recolour::pixel` for a block: the channels taken apart into a row of
/// 16-bit numbers each, so that every step is one operation along a row.
///
/// The compiler vectorises this, but poorly: it does not find the one
/// instruction that is `q15` (`pmulhrsw`, NEON's `vqrdmulh`) and multiplies
/// in 32 bits instead, at half the pixels a step. Two other ways of writing
/// the block were measured and were slower still. So this is the slowest of
/// the row loops, about 2.5 ns a pixel on the x86-64 baseline against 0.6 to
/// 1 for the rest, and where the processor has AVX2 it is not used at all:
/// `x86.rs` has the stage written in vector instructions.
#[inline(always)]
fn recoloured_block<const DESATURATE: bool>(
    texels: &[u8; BYTES],
    words: &[i16; 16],
) -> [u8; BYTES] {
    let mut colour = [[0i16; PIXELS]; 3];
    let mut alpha = [0i16; PIXELS];
    for (index, texel) in texels.chunks_exact(4).enumerate() {
        colour[0][index] = (texel[0] as i16) << 6;
        colour[1][index] = (texel[1] as i16) << 6;
        colour[2][index] = (texel[2] as i16) << 6;
        alpha[index] = texel[3] as i16;
    }
    if DESATURATE {
        let mut luma = [0i16; PIXELS];
        for (index, luma) in luma.iter_mut().enumerate() {
            *luma = q15(colour[0][index], words[5])
                .saturating_add(q15(colour[1][index], words[6]))
                .saturating_add(q15(colour[2][index], words[7]));
        }
        for channel in &mut colour {
            for (value, luma) in channel.iter_mut().zip(&luma) {
                *value = value.wrapping_add(q15(luma.saturating_sub(*value), words[8]));
            }
        }
    }
    // Alpha as Q15 (128.5 a step puts 255 on 32767), times its multiplier.
    let mut strength = [0i16; PIXELS];
    for (strength, &alpha) in strength.iter_mut().zip(&alpha) {
        *strength = q15((alpha << 7) + (alpha >> 1), words[3]);
    }
    let mut through = [[0u8; PIXELS]; 4];
    for channel in 0..3 {
        for index in 0..PIXELS {
            let value = q15(colour[channel][index], words[channel])
                .saturating_add(words[12 + channel])
                .min(words[15]);
            through[channel][index] = narrow::<6>(q15(value, strength[index]));
        }
    }
    for index in 0..PIXELS {
        through[3][index] = narrow::<7>(q15(alpha[index] << 7, words[4]));
    }
    let mut out = [0u8; BYTES];
    for (index, pixel) in out.chunks_exact_mut(4).enumerate() {
        pixel[0] = through[0][index];
        pixel[1] = through[1][index];
        pixel[2] = through[2][index];
        pixel[3] = through[3][index];
    }
    out
}
