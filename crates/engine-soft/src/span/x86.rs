//! The colour stage (`shade::Recolour`) in AVX2 instructions, for x86-64
//! processors that have them (ADR 0097).
//!
//! This is the one row loop written in vector instructions for x86-64. The
//! others are left to the compiler (`wide.rs`), which does them well. It does
//! this one badly: the stage is five multiplies of Q15 numbers a channel,
//! each a single instruction here (`vpmulhrsw`), and the compiler does not
//! find that instruction and multiplies in 32 bits at half the width.
//! Measured on rows of 640 pixels, 0.5 ns a pixel here against 2.2 for the
//! compiler's best with AVX2 allowed.
//!
//! The arithmetic is `Recolour::pixel`'s, step for step, which is also the
//! NEON assembly's (`neon.rs`): the three must give the same bytes, and
//! `level_tests.rs` compares this one with the single-pixel function for
//! every value of every channel. Eight pixels a step, each channel widened
//! to 16 bits, so a pixel is four neighbouring numbers and a 256-bit register
//! holds four pixels:
//!
//! - what a channel needs of its own pixel's alpha or luma is brought beside
//!   it by a shuffle within the pixel;
//! - where alpha's result is a different expression from colour's, both are
//!   computed for all four numbers and blended by position.
//!
//! Every function here is compiled for AVX2 and is only to be called on a
//! processor that has it: `levels.rs` holds that proof (`Level`).

use std::arch::x86_64::*;

use crate::shade::Recolour;

/// Pixels a step: 32 bytes in, two registers of 16-bit numbers.
pub(super) const STEP: usize = 8;

/// A pixel's four 16-bit words in every pixel of a register.
#[target_feature(enable = "avx2")]
fn each_pixel(red: i16, green: i16, blue: i16, alpha: i16) -> __m256i {
    _mm256_setr_epi16(
        red, green, blue, alpha, red, green, blue, alpha, red, green, blue, alpha, red, green,
        blue, alpha,
    )
}

/// What a row needs of a stage, a word a channel in every pixel.
struct Words {
    /// Each colour channel's multiplier and addend; alpha's are not used.
    multiply: __m256i,
    add: __m256i,
    /// The luma weights, nothing for alpha.
    weight: __m256i,
    desaturation: __m256i,
    /// Alpha's two multipliers: for the strength of the colour, and for the
    /// coverage written to the alpha byte.
    strength: __m256i,
    coverage: __m256i,
    /// The most a colour may be before alpha scales it.
    one: __m256i,
}

impl Words {
    #[target_feature(enable = "avx2")]
    fn of(words: &[i16; 16]) -> Self {
        Self {
            multiply: each_pixel(words[0], words[1], words[2], 0),
            add: each_pixel(words[12], words[13], words[14], 0),
            weight: each_pixel(words[5], words[6], words[7], 0),
            desaturation: _mm256_set1_epi16(words[8]),
            strength: _mm256_set1_epi16(words[3]),
            coverage: _mm256_set1_epi16(words[4]),
            one: _mm256_set1_epi16(words[15]),
        }
    }
}

/// Four texels, a 16-bit word a channel, through the stage: four pixels the
/// same way, each channel in the low byte of its word and ready to pack.
#[target_feature(enable = "avx2")]
fn through<const DESATURATE: bool>(texels: __m256i, words: &Words) -> __m256i {
    // The fourth word of each pixel in all four: its alpha.
    let alpha = _mm256_shufflehi_epi16::<0xff>(_mm256_shufflelo_epi16::<0xff>(texels));
    // Colour with six fractional bits, as the single-pixel stage holds it.
    let mut colour = _mm256_slli_epi16::<6>(texels);
    if DESATURATE {
        // Each channel times its weight; alpha's weight is nothing.
        let weighed = _mm256_mulhrs_epi16(colour, words.weight);
        // A pixel is 64 bits: shifting it right by a word, then by two,
        // brings green's and blue's products under red's. The two adds
        // saturate in the order the single-pixel stage adds them.
        let luma = _mm256_adds_epi16(weighed, _mm256_srli_epi64::<16>(weighed));
        let luma = _mm256_adds_epi16(luma, _mm256_srli_epi64::<32>(weighed));
        // The first word of each pixel, which is now its luma, in all four.
        let luma = _mm256_shufflehi_epi16::<0>(_mm256_shufflelo_epi16::<0>(luma));
        let toward = _mm256_mulhrs_epi16(_mm256_subs_epi16(luma, colour), words.desaturation);
        colour = _mm256_add_epi16(colour, toward);
    }
    // Alpha as Q15: 128.5 a step puts 255 on 32767.
    let alpha_q15 = _mm256_add_epi16(_mm256_slli_epi16::<7>(alpha), _mm256_srli_epi16::<1>(alpha));
    let strength = _mm256_mulhrs_epi16(alpha_q15, words.strength);
    let value = _mm256_adds_epi16(_mm256_mulhrs_epi16(colour, words.multiply), words.add);
    let value = _mm256_min_epi16(value, words.one);
    // Rounding shifts right; the pack that follows holds each to a byte.
    let colour = _mm256_mulhrs_epi16(value, strength);
    let colour = _mm256_srai_epi16::<6>(_mm256_adds_epi16(colour, _mm256_set1_epi16(1 << 5)));
    let coverage = _mm256_mulhrs_epi16(_mm256_slli_epi16::<7>(alpha), words.coverage);
    let coverage = _mm256_srai_epi16::<7>(_mm256_adds_epi16(coverage, _mm256_set1_epi16(1 << 6)));
    // Coverage in each pixel's fourth word, colour in the other three.
    _mm256_blend_epi16::<0b1000_1000>(colour, coverage)
}

/// `pixels` texels at `src` through `stage`, to `dst`.
///
/// # Safety
/// The processor has AVX2. `src` points to `pixels * 4` readable bytes and
/// `dst` to as many writable ones: the same bytes, or bytes that do not
/// overlap them.
#[target_feature(enable = "avx2")]
#[inline(never)]
pub(super) unsafe fn recolour(dst: *mut u8, src: *const u8, pixels: usize, stage: &Recolour) {
    // SAFETY: the caller's guarantee, passed on.
    unsafe {
        match stage.desaturates {
            true => recolour_as::<true>(dst, src, pixels, stage),
            false => recolour_as::<false>(dst, src, pixels, stage),
        }
    }
}

/// # Safety
/// As [`recolour`].
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn recolour_as<const DESATURATE: bool>(
    dst: *mut u8,
    src: *const u8,
    pixels: usize,
    stage: &Recolour,
) {
    let words = Words::of(&stage.words);
    let steps = pixels / STEP;
    for step in 0..steps {
        // SAFETY: `step * 32 + 32 <= pixels * 4`, within both rows. The 32
        // bytes are read before any of them is written, so a row onto itself
        // is safe.
        unsafe {
            let at = step * STEP * 4;
            let texels = _mm256_loadu_si256(src.add(at).cast());
            // Bytes to words: the low four pixels, and the high four.
            let low = _mm256_cvtepu8_epi16(_mm256_castsi256_si128(texels));
            let high = _mm256_cvtepu8_epi16(_mm256_extracti128_si256::<1>(texels));
            let low = through::<DESATURATE>(low, &words);
            let high = through::<DESATURATE>(high, &words);
            // The pack takes half of each register in turn; put the halves
            // back in the order of the row.
            let packed = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_packus_epi16(low, high));
            _mm256_storeu_si256(dst.add(at).cast(), packed);
        }
    }
    for index in steps * STEP..pixels {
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
