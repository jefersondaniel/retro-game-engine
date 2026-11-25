//! The pixel loops: one row of source pixels blended into one row of the frame.
//!
//! Every pixel is four bytes, R, G, B, A. The frame holds premultiplied colour,
//! as the GL targets do (ADR 0032). Each loop walks two contiguous byte rows
//! and does only 16-bit integer work per channel.
//!
//! Each row function has three ways to do its work, and this file chooses:
//!
//! - A pixel at a time, by the single-pixel functions here and in `shade.rs`.
//!   They are the definition of every loop: whatever else runs must give
//!   their bytes, and the tests compare. They also finish a row, and do all
//!   of a row too short for anything else.
//! - On 32-bit ARM, whole blocks of eight pixels in NEON assembly
//!   (`span/neon.rs`, ADR 0093), built for the `thumbv7neon-*` targets alone
//!   (`build.rs` sets `engine_soft_neon`). Only a run on an ARM machine
//!   exercises it.
//! - On every other processor, whole blocks of sixteen pixels in loops
//!   written for the compiler to vectorise (`span/wide.rs`), compiled again
//!   for AVX2 on x86-64 and chosen at run time (`span/levels.rs`), with the
//!   colour stage alone written in AVX2 instructions (`span/x86.rs`):
//!   ADR 0097. `span/bench.rs` times them.
//!
//! The row functions are `#[inline(never)]`: one call a scanline costs nothing
//! next to the pixels, and a loop that stays its own function can be found in a
//! disassembly and in a profile.
//!
//! What belongs elsewhere: choosing texels (`source.rs`), tints and colour
//! transforms (`shade.rs`), which pixels a quad covers (`quad.rs`).

use crate::shade::Recolour;
use crate::PixelOrder;

pub mod bench;
mod levels;
#[cfg(engine_soft_neon)]
mod neon;
mod wide;
#[cfg(target_arch = "x86_64")]
mod x86;

pub use levels::Level;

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

/// Copy whole pixels between a band and the frame, which holds them in
/// `order`. The same call both ways: exchanging red and blue undoes itself.
#[inline(never)]
pub(crate) fn copy_in_order(dst: &mut [u8], src: &[u8], order: PixelOrder) {
    if order == PixelOrder::Rgba {
        return dst.copy_from_slice(src);
    }
    assert_eq!(dst.len(), src.len());
    // Whole words, shifted and masked: a form compilers turn into vector
    // code, where a loop moving single bytes about is left a byte at a time.
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let pixel = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let exchanged =
            (pixel & 0xff00_ff00) | ((pixel & 0x00ff_0000) >> 16) | ((pixel & 0x0000_00ff) << 16);
        d.copy_from_slice(&exchanged.to_le_bytes());
    }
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

/// Whether a row is blended a pixel at a time, and not handed to the block
/// loops of `wide.rs`.
///
/// A row shorter than a block has nothing for them, and they cost more to
/// enter than a few pixels cost to blend: the letters of a line of text are
/// rows like that. And on 32-bit ARM it is every row that reaches here: what
/// the NEON assembly leaves is less than a block, and the loops it has no
/// assembly for stay the single-pixel loops that were measured on that
/// processor (ADR 0093).
#[inline(always)]
fn by_the_pixel(row: &[u8]) -> bool {
    cfg!(engine_soft_neon) || row.len() < wide::PIXELS * 4
}

/// `blend` for each pixel of a row and the texel under it.
#[inline(always)]
fn each(dst: &mut [u8], src: &[u8], blend: impl Fn(&mut [u8], &[u8])) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        blend(d, s);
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
    if by_the_pixel(dst) {
        return each(dst, src, over_straight_pixel);
    }
    levels::over_straight(Level::best(), dst, src);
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
    if by_the_pixel(dst) {
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4).rev()) {
            over_straight_pixel(d, s);
        }
        return;
    }
    levels::over_straight_reversed(Level::best(), dst, src);
}

/// One texel through a tint: each channel times its multiplier, colour
/// channels plus their addend.
#[inline(always)]
pub(crate) fn tinted(s: &[u8], tint: &[u8; 8]) -> [u8; 4] {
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
    if by_the_pixel(dst) {
        return each(dst, src, |d, s| over_straight_pixel(d, &tinted(s, tint)));
    }
    levels::over_straight_tinted(Level::best(), dst, src, tint);
}

/// A palette of 256 colours, which an indexed texel names one of.
pub(crate) type Palette = [[u8; 4]; 256];

/// How the palette loops blend one looked-up colour: `STRAIGHT` as
/// `over_straight` does a texel, otherwise as `combine_premultiplied` does one
/// with `Combine::Over`, unclamped.
#[inline(always)]
fn over_texel<const STRAIGHT: bool>(d: &mut [u8; 4], texel: [u8; 4]) {
    if texel[3] == 255 {
        // Nothing of the frame is kept; a premultiplied colour is stored as
        // it is, as the saturating sum of the general case leaves it.
        *d = texel;
    } else if STRAIGHT {
        if texel[3] != 0 {
            over_straight_pixel(d, &texel);
        }
    } else if texel != [0; 4] {
        // Colour without coverage is not nothing: additive weights make it.
        let keep = 255 - texel[3] as u16;
        for (d, s) in d.iter_mut().zip(texel) {
            *d = s.saturating_add(div255(*d as u16 * keep));
        }
    }
}

/// Indexed texels looked up and blended, four at a time, `REVERSED` reading
/// the indices right to left.
///
/// Nearly every texel of an indexed sprite is opaque or absent, and they come
/// in runs, so four are looked up and tested together: four opaque ones are
/// four loads and one store of sixteen bytes, four absent ones are nothing,
/// and only a mixed four is taken a texel at a time.
#[inline(always)]
fn over_indexed<const STRAIGHT: bool, const REVERSED: bool>(
    dst: &mut [u8],
    indices: &[u8],
    palette: &Palette,
) {
    let (frame, _) = dst.as_chunks_mut::<4>();
    let pixels = indices.len().min(frame.len());
    let frame = &mut frame[..pixels];
    let indices = &indices[..frame.len()];
    let (fours, rest) = frame.as_chunks_mut::<4>();
    // In pixel order: the last indices first when reversed.
    let (index_fours, index_rest) = if REVERSED {
        let (rest, fours) = indices.as_rchunks::<4>();
        (fours, rest)
    } else {
        indices.as_chunks::<4>()
    };
    let draw = |four: &mut [[u8; 4]; 4], from: [u8; 4]| {
        let from = if REVERSED {
            [from[3], from[2], from[1], from[0]]
        } else {
            from
        };
        // Words, so that the four stay in registers through the tests and
        // an opaque four is stored from them.
        let words = from.map(|index| u32::from_le_bytes(palette[index as usize]));
        let all = words[0] & words[1] & words[2] & words[3];
        let any = words[0] | words[1] | words[2] | words[3];
        if all >> 24 == 255 {
            *four = words.map(u32::to_le_bytes);
        } else if (STRAIGHT && any >> 24 != 0) || (!STRAIGHT && any != 0) {
            blend_four::<STRAIGHT>(four, from, palette);
        }
    };
    if REVERSED {
        for (four, from) in fours.iter_mut().zip(index_fours.iter().rev()) {
            draw(four, *from);
        }
    } else {
        for (four, from) in fours.iter_mut().zip(index_fours) {
            draw(four, *from);
        }
    }
    for (position, d) in rest.iter_mut().enumerate() {
        let index = if REVERSED {
            index_rest[index_rest.len() - 1 - position]
        } else {
            index_rest[position]
        };
        over_texel::<STRAIGHT>(d, palette[index as usize]);
    }
}

/// Four pixels of which some are neither opaque nor absent: an edge. Apart
/// from the loop that calls it, which stays small without it.
#[inline(never)]
fn blend_four<const STRAIGHT: bool>(four: &mut [[u8; 4]; 4], from: [u8; 4], palette: &Palette) {
    // Looked up again from the indices, which are one word to pass: handing
    // the four colours over would put them on the stack for every four,
    // opaque ones included.
    for (d, index) in four.iter_mut().zip(from) {
        over_texel::<STRAIGHT>(d, palette[index as usize]);
    }
}

/// `over_straight` of indexed texels: each index is looked up in a palette of
/// straight-alpha colours and blended, in one pass over the row.
///
/// This is how an indexed sprite is drawn. An opaque texel is copied, an
/// absent one skipped, and an edge texel with partial alpha is blended by the
/// arithmetic `over_straight` uses, so the bytes are the ones looking the row
/// up first and blending it would give. There is no vector form: a NEON
/// register cannot index a table of 256 words, and a lookup followed by the
/// vector blend costs three times this.
#[inline(never)]
pub(crate) fn indexed_over_straight(dst: &mut [u8], indices: &[u8], palette: &Palette) {
    over_indexed::<true, false>(dst, indices, palette);
}

/// `indexed_over_straight` with the indices read right to left: a 1:1 sprite
/// mirrored horizontally.
#[inline(never)]
pub(crate) fn indexed_over_straight_reversed(dst: &mut [u8], indices: &[u8], palette: &Palette) {
    over_indexed::<true, true>(dst, indices, palette);
}

/// `combine_premultiplied` as `Combine::Over`, unclamped, of indexed texels
/// looked up in a palette of premultiplied colours: what a palette that has
/// been through a draw's colour stage holds (`draw.rs`).
#[inline(never)]
pub(crate) fn indexed_over_premultiplied(dst: &mut [u8], indices: &[u8], palette: &Palette) {
    over_indexed::<false, false>(dst, indices, palette);
}

/// `indexed_over_premultiplied` with the indices read right to left.
#[inline(never)]
pub(crate) fn indexed_over_premultiplied_reversed(
    dst: &mut [u8],
    indices: &[u8],
    palette: &Palette,
) {
    over_indexed::<false, true>(dst, indices, palette);
}

/// Indexed texels of one texture row, scaled along it: pixel `n` of `dst`
/// takes the texel at the fixed-point column `u + n·du` of `row`.
///
/// An enlarged sprite shows each texel several pixels running, so a texel is
/// looked up once and written for as long as the column stays on it: a pixel
/// of an opaque run is one store, and one of an absent run nothing.
#[inline(always)]
fn over_indexed_stepped<const STRAIGHT: bool>(
    dst: &mut [u8],
    row: &[u8],
    palette: &Palette,
    (u, du): (i64, i64),
) {
    let (frame, _) = dst.as_chunks_mut::<4>();
    let mut pixels = frame.iter_mut();
    let Some(mut d) = pixels.next() else {
        return;
    };
    // The column and its fraction apart, each a machine word: a step is an
    // add and an add with carry, and "still this texel" one compare.
    let (mut column, mut fraction) = ((u >> 32) as usize, u as u32);
    let (step, step_fraction) = ((du >> 32) as usize, du as u32);
    // Step to the next pixel; leave the function after the last one, and
    // the loop this is in when the column moves to another texel.
    macro_rules! next_pixel {
        ($texel:ident) => {
            let (sum, carry) = fraction.overflowing_add(step_fraction);
            fraction = sum;
            column = column.wrapping_add(step).wrapping_add(carry as usize);
            match pixels.next() {
                Some(next) => d = next,
                None => return,
            }
            if column != $texel {
                break;
            }
        };
    }
    loop {
        let texel = column;
        let colour = palette[row[texel] as usize];
        let word = u32::from_le_bytes(colour);
        if word >> 24 == 255 {
            loop {
                *d = word.to_le_bytes();
                next_pixel!(texel);
            }
        } else if (STRAIGHT && word >> 24 == 0) || word == 0 {
            loop {
                next_pixel!(texel);
            }
        } else {
            loop {
                over_texel::<STRAIGHT>(d, colour);
                next_pixel!(texel);
            }
        }
    }
}

/// How many pixels running each texel of an enlarged row is shown for: the
/// same for every row of a quad, so it is worked out once a quad and each row
/// is then drawn a texel at a time, with no stepping between pixels.
#[derive(Default)]
pub(crate) struct Runs {
    /// The first column, the step and the pixel count these are for.
    of: Option<(i64, i64, usize)>,
    /// The runs of an enlargement by a whole number, which is nearly every
    /// enlargement there is: found without walking the row.
    uniform: Option<Uniform>,
    /// Any other enlargement's runs, which are worked out as they are drawn.
    stepped: Stepped,
}

/// The runs of an enlargement by any amount, a run at a time, with no pass
/// over the row to find them and nothing stored for it.
///
/// With a step of `step` units of 2^-32 texel a pixel, a run that begins
/// `over` units into its texel (always less than a step) lasts
/// `ceil((2^32 - over) / step)` pixels. Writing 2^32 as `long * step +
/// short_by`, that is `long` pixels, and one more when `over < short_by`;
/// and the next run begins `over - short_by` units in, plus a step when
/// that went below nothing. So a run costs a compare and an addition.
///
/// A step that falls along the row is the same with the row read backwards
/// and the first run's start mirrored within its texel, which keeps a
/// coordinate exactly on a texel's edge in the texel it is in.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Stepped {
    /// The first run's pixels, before the span's end cuts it.
    first: usize,
    long: usize,
    step: u32,
    short_by: u32,
    /// How far into its texel the second run begins.
    over: u32,
}

impl Stepped {
    fn of(u: i64, du: i64, count: usize) -> Self {
        // A step of a texel or more is no enlargement; of nothing, one run.
        let step = u32::try_from(du.unsigned_abs()).unwrap_or(0);
        if step == 0 {
            return Self {
                first: count,
                long: count,
                ..Self::default()
            };
        }
        let fraction = u as u32;
        let phase = match du < 0 {
            true => !fraction,
            false => fraction,
        };
        // `ceil((2^32 - phase) / step)`, from a division in 32 bits.
        let first = (!phase / step) as u64 + 1;
        let over = (phase as u64 + first * step as u64 - (1u64 << 32)) as u32;
        // 2^32 divided by the step, from the division of 2^32 - 1.
        let (whole, rest) = ((u32::MAX / step) as u64, u32::MAX % step);
        let (long, short_by) = match rest + 1 == step {
            true => (whole + 1, 0),
            false => (whole, rest + 1),
        };
        // A step of one unit makes runs of 2^32 pixels, which a `usize` of
        // 32 bits does not hold: a run is cut at the span's length before
        // it is narrowed, which is where the span would end it anyway.
        let cut = |pixels: u64| pixels.min(count.max(1) as u64) as usize;
        Self {
            first: cut(first),
            long: cut(long),
            step,
            short_by,
            over,
        }
    }

    /// The length of each run in turn: the first, then every one after it.
    fn lengths(self) -> impl Iterator<Item = usize> {
        let mut over = self.over;
        let after = std::iter::repeat_with(move || {
            let longer = over < self.short_by;
            over = match longer {
                true => over + (self.step - self.short_by),
                false => over - self.short_by,
            };
            self.long + longer as usize
        });
        std::iter::once(self.first).chain(after)
    }
}

/// Runs that are all `length` pixels but the first and the last, which the
/// frame or a clip may have cut: `first` pixels, then `whole` runs, then
/// `last` pixels (none when the row ends with a whole run).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Uniform {
    first: usize,
    length: usize,
    whole: usize,
    last: usize,
}

impl Runs {
    /// The runs of a span of `count` pixels that starts at the fixed-point
    /// column `u` and steps `du`, which is less than a texel either way.
    /// Free when they are the ones asked for last.
    pub(crate) fn prepare(&mut self, u: i64, du: i64, count: usize) {
        if self.of == Some((u, du, count)) {
            return;
        }
        self.of = Some((u, du, count));
        self.uniform = Self::uniform(u, du, count);
        if self.uniform.is_none() {
            self.stepped = Stepped::of(u, du, count);
        }
    }

    /// The runs when they are uniform, from a few pixels: the first run and
    /// the second are stepped through, and the rest follow if the last run
    /// begins and ends where runs of the second's length would put it. That
    /// is enough: where the column changes moves steadily along the row, so
    /// a pattern that holds at both ends holds between them.
    ///
    /// This is what a quad pays in every band it is drawn in, so it must not
    /// be a walk of the row: at two rows a band that walk cost half as much
    /// again as drawing them.
    fn uniform(u: i64, du: i64, count: usize) -> Option<Uniform> {
        let column = |pixel: usize| u.wrapping_add(du.wrapping_mul(pixel as i64)) >> 32;
        let texel = |run: usize| match du < 0 {
            true => column(0) - run as i64,
            false => column(0) + run as i64,
        };
        // Few steps: a run is as long as the enlargement.
        const LONGEST: usize = 64;
        let first = (1..count.min(LONGEST)).find(|&pixel| column(pixel) != texel(0))?;
        let second =
            (first + 1..count.min(first + LONGEST)).find(|&pixel| column(pixel) != texel(1))?;
        let length = second - first;
        let (whole, last) = ((count - first) / length, (count - first) % length);
        if column(first) != texel(1) || length < 2 || whole == 0 {
            return None;
        }
        // The last whole run: its first pixel, the one before, its last.
        let begins = first + (whole - 1) * length;
        let ends = begins + length;
        let whole_run = column(begins) == texel(whole)
            && column(begins - 1) == texel(whole - 1)
            && column(ends - 1) == texel(whole);
        // The pixels after it are one more texel's, to the end of the row.
        let rest = last == 0
            || (column(ends) == texel(whole + 1) && column(count - 1) == texel(whole + 1));
        (whole_run && rest).then_some(Uniform {
            first,
            length,
            whole,
            last,
        })
    }
}

/// What a run of pixels does with its texel's colour.
trait Draw {
    /// The colour is every pixel of `run`'s.
    fn run(run: &mut [[u8; 4]], colour: u32);
    /// The same for a run of a length known when compiling: no loop.
    fn fixed<const N: usize>(run: &mut [[u8; 4]; N], colour: u32);
}

/// Blend it over the frame; `STRAIGHT` as for `over_texel`.
struct Over<const STRAIGHT: bool>;

impl<const STRAIGHT: bool> Draw for Over<STRAIGHT> {
    #[inline(always)]
    fn run(run: &mut [[u8; 4]], colour: u32) {
        if colour >> 24 == 255 {
            for d in run {
                *d = colour.to_le_bytes();
            }
        } else if (STRAIGHT && colour >> 24 != 0) || (!STRAIGHT && colour != 0) {
            blend_run::<STRAIGHT>(run, colour.to_le_bytes());
        }
    }

    #[inline(always)]
    fn fixed<const N: usize>(run: &mut [[u8; 4]; N], colour: u32) {
        if colour >> 24 == 255 {
            *run = [colour.to_le_bytes(); N];
        } else if (STRAIGHT && colour >> 24 != 0) || (!STRAIGHT && colour != 0) {
            blend_run::<STRAIGHT>(run, colour.to_le_bytes());
        }
    }
}

/// Store it: the row is being looked up, to be blended by another loop.
struct Copy;

impl Draw for Copy {
    #[inline(always)]
    fn run(run: &mut [[u8; 4]], colour: u32) {
        for d in run {
            *d = colour.to_le_bytes();
        }
    }

    #[inline(always)]
    fn fixed<const N: usize>(run: &mut [[u8; 4]; N], colour: u32) {
        *run = [colour.to_le_bytes(); N];
    }
}

/// `draw_runs` for runs that are not all one length, which are worked out
/// as they are drawn (`Stepped`). Apart, so that the loop for runs of one
/// length, which is nearly every enlarged row, is compiled as it was
/// without this one beside it: together they measured a sixth slower.
#[inline(never)]
fn draw_stepped_runs<'a, D: Draw, T: Iterator<Item = &'a u8>>(
    frame: &mut [[u8; 4]],
    texels: T,
    palette: &Palette,
    stepped: Stepped,
) {
    let mut start = 0usize;
    for (index, length) in texels.zip(stepped.lengths()) {
        // The span's end cuts its last run.
        let end = start.saturating_add(length).min(frame.len());
        D::run(
            &mut frame[start..end],
            u32::from_le_bytes(palette[*index as usize]),
        );
        if end == frame.len() {
            return;
        }
        start = end;
    }
}

/// Indexed texels of one texture row, enlarged along it: each of `texels`,
/// in the order they are shown, covers the next of `runs` pixels of `dst`.
/// A texel is looked up once; its pixels are then stores, or nothing.
#[inline(always)]
fn draw_runs<'a, D: Draw>(
    dst: &mut [u8],
    mut texels: impl Iterator<Item = &'a u8>,
    palette: &Palette,
    runs: &Runs,
) {
    let (frame, _) = dst.as_chunks_mut::<4>();
    let colour = |index: &u8| u32::from_le_bytes(palette[*index as usize]);
    let Some(uniform) = runs.uniform else {
        // Handed over whole: lending it would keep it in memory for the
        // loops below too, which read it once a texel.
        return draw_stepped_runs::<D, _>(frame, texels, palette, runs.stepped);
    };
    let Uniform {
        first,
        length,
        whole,
        last,
    } = uniform;
    if frame.len() != first + whole * length + last {
        return;
    }
    let (head, rest) = frame.split_at_mut(first);
    let (middle, tail) = rest.split_at_mut(whole * length);
    if let Some(index) = texels.next() {
        D::run(head, colour(index));
    }
    // The runs come first in each pair: when they end, no texel is taken
    // that the last run still needs.
    macro_rules! whole_runs {
        ($length:literal) => {
            for (run, index) in middle
                .as_chunks_mut::<$length>()
                .0
                .iter_mut()
                .zip(&mut texels)
            {
                D::fixed(run, colour(index));
            }
        };
    }
    match length {
        2 => whole_runs!(2),
        3 => whole_runs!(3),
        4 => whole_runs!(4),
        _ => {
            for (run, index) in middle.chunks_exact_mut(length).zip(&mut texels) {
                D::run(run, colour(index));
            }
        }
    }
    if let (true, Some(index)) = (last > 0, texels.next()) {
        D::run(tail, colour(index));
    }
}

/// A run of pixels under one translucent colour. Apart from the loops that
/// call it, which are for opaque and absent texels and stay small without it.
#[inline(never)]
fn blend_run<const STRAIGHT: bool>(run: &mut [[u8; 4]], colour: [u8; 4]) {
    for d in run {
        over_texel::<STRAIGHT>(d, colour);
    }
}

/// `indexed_over_straight` of a texture row enlarged along it. `row` is the
/// whole texture row and `first` the column of the first pixel; `reversed`
/// shows the columns before it, right to left, and not those after it.
#[inline(never)]
pub(crate) fn indexed_over_straight_runs(
    dst: &mut [u8],
    (row, first, reversed): (&[u8], usize, bool),
    palette: &Palette,
    runs: &Runs,
) {
    if reversed {
        let texels = row[..(first + 1).min(row.len())].iter().rev();
        draw_runs::<Over<true>>(dst, texels, palette, runs);
    } else {
        let texels = row[first.min(row.len())..].iter();
        draw_runs::<Over<true>>(dst, texels, palette, runs);
    }
}

/// `indexed_over_premultiplied` of a texture row enlarged along it.
#[inline(never)]
pub(crate) fn indexed_over_premultiplied_runs(
    dst: &mut [u8],
    (row, first, reversed): (&[u8], usize, bool),
    palette: &Palette,
    runs: &Runs,
) {
    if reversed {
        let texels = row[..(first + 1).min(row.len())].iter().rev();
        draw_runs::<Over<false>>(dst, texels, palette, runs);
    } else {
        let texels = row[first.min(row.len())..].iter();
        draw_runs::<Over<false>>(dst, texels, palette, runs);
    }
}

/// `look_up` of a texture row enlarged along it: the row of pixels another
/// loop then blends, for the palettes and blends the single loops are not
/// for.
#[inline(never)]
pub(crate) fn look_up_runs(
    dst: &mut [u8],
    (row, first, reversed): (&[u8], usize, bool),
    palette: &Palette,
    runs: &Runs,
) {
    if reversed {
        let texels = row[..(first + 1).min(row.len())].iter().rev();
        draw_runs::<Copy>(dst, texels, palette, runs);
    } else {
        let texels = row[first.min(row.len())..].iter();
        draw_runs::<Copy>(dst, texels, palette, runs);
    }
}

/// `indexed_over_straight` of a texture row scaled along it; see
/// `over_indexed_stepped`. The caller has checked that every column read is
/// inside `row`; one outside it panics.
#[inline(never)]
pub(crate) fn indexed_over_straight_stepped(
    dst: &mut [u8],
    row: &[u8],
    palette: &Palette,
    step: (i64, i64),
) {
    over_indexed_stepped::<true>(dst, row, palette, step);
}

/// `indexed_over_premultiplied` of a texture row scaled along it.
#[inline(never)]
pub(crate) fn indexed_over_premultiplied_stepped(
    dst: &mut [u8],
    row: &[u8],
    palette: &Palette,
    step: (i64, i64),
) {
    over_indexed_stepped::<false>(dst, row, palette, step);
}

/// Indexed texels looked up in a palette, into a row of pixels.
#[inline(never)]
pub(crate) fn look_up(dst: &mut [u8], indices: &[u8], palette: &Palette) {
    let (pixels, _) = dst.as_chunks_mut::<4>();
    let count = pixels.len().min(indices.len());
    // Four at a time: the four lookups do not wait for one another, where
    // one a turn waits out two loads a pixel on an in-order processor.
    let (fours, rest) = pixels[..count].as_chunks_mut::<4>();
    let (index_fours, index_rest) = indices[..count].as_chunks::<4>();
    for (four, from) in fours.iter_mut().zip(index_fours) {
        let words = from.map(|index| u32::from_le_bytes(palette[index as usize]));
        *four = words.map(u32::to_le_bytes);
    }
    for (pixel, &index) in rest.iter_mut().zip(index_rest) {
        *pixel = palette[index as usize];
    }
}

/// A row of premultiplied texels times a colour, each channel by its own
/// byte of `by` (255 is one): the tint of a draw whose texture is
/// premultiplied, which is coloured text. `src` and `dst` are as long.
///
/// A texel's colour is limited to its alpha before alpha is scaled, where the
/// shader limits it, so the result needs no clamp when it is combined.
#[inline(never)]
pub(crate) fn multiply_premultiplied(dst: &mut [u8], src: &[u8], by: [u8; 4]) {
    assert_eq!(dst.len(), src.len());
    if by_the_pixel(dst) {
        let (pixels, _) = dst.as_chunks_mut::<4>();
        for (pixel, texel) in pixels.iter_mut().zip(src.as_chunks::<4>().0) {
            *pixel = multiplied(*texel, by);
        }
        return;
    }
    levels::multiply_premultiplied(Level::best(), dst, src, by);
}

/// `multiply_premultiplied` of a row onto itself.
#[inline(never)]
pub(crate) fn multiply_premultiplied_in_place(row: &mut [u8], by: [u8; 4]) {
    if by_the_pixel(row) {
        for pixel in row.as_chunks_mut::<4>().0 {
            *pixel = multiplied(*pixel, by);
        }
        return;
    }
    levels::multiply_premultiplied_in_place(Level::best(), row, by);
}

#[inline(always)]
pub(crate) fn multiplied(texel: [u8; 4], by: [u8; 4]) -> [u8; 4] {
    let alpha = texel[3];
    let channel = |index: usize| {
        let colour = div255(texel[index] as u16 * by[index] as u16).min(alpha);
        div255(colour as u16 * by[3] as u16)
    };
    [
        channel(0),
        channel(1),
        channel(2),
        div255(alpha as u16 * by[3] as u16),
    ]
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
                    (Combine::Replace, _) => return combine_rest(dst, src, combine, clamp),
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
    combine_rest(dst, src, combine, clamp);
}

/// `combine_premultiplied` for what no assembly took: all of the row, or
/// the pixels after its last block.
#[inline(always)]
fn combine_rest(dst: &mut [u8], src: &[u8], combine: Combine, clamp: bool) {
    if combine == Combine::Replace && !clamp {
        return dst.copy_from_slice(src);
    }
    if by_the_pixel(dst) {
        return each(dst, src, |d, s| combine_pixel(d, s, combine, clamp));
    }
    levels::combine(Level::best(), dst, src, combine, clamp);
}

/// One pixel of `combine_premultiplied`: what the row loops must give, and
/// what finishes a row after its last whole block.
#[inline(always)]
fn combine_pixel(d: &mut [u8], s: &[u8], combine: Combine, clamp: bool) {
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

/// A row of straight-alpha texels through a draw's colour stage
/// (`shade::Recolour`), into `dst` as premultiplied pixels ready to combine.
#[inline(never)]
pub(crate) fn recolour(dst: &mut [u8], src: &[u8], stage: &Recolour) {
    assert_eq!(dst.len(), src.len());
    #[cfg(engine_soft_neon)]
    let (dst, src) = {
        let blocks = dst.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = dst.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        // SAFETY: `head` is `blocks` whole blocks, `src` is as long as
        // `dst`, and a shared and an exclusive slice do not overlap.
        unsafe { recolour_blocks(head.as_mut_ptr(), src.as_ptr(), blocks, stage) };
        (tail, &src[head.len()..])
    };
    let level = Level::best();
    // This loop's step is shorter than a block where it is written by hand.
    if cfg!(engine_soft_neon) || dst.len() < level.recolour_step() * 4 {
        return each(dst, src, |d, s| d.copy_from_slice(&stage.pixel(pixel(s))));
    }
    levels::recolour(level, dst, src, stage);
}

/// `recolour` of a row onto itself.
#[inline(never)]
pub(crate) fn recolour_in_place(row: &mut [u8], stage: &Recolour) {
    #[cfg(engine_soft_neon)]
    let row = {
        let blocks = row.len() / (neon::BLOCK_PIXELS * 4);
        let (head, tail) = row.split_at_mut(blocks * neon::BLOCK_PIXELS * 4);
        // One pointer for both: a second one taken from `head` to read
        // through would end the first one's right to write.
        let blocks_at = head.as_mut_ptr();
        // SAFETY: `head` is `blocks` whole blocks, read and written a block
        // at a time, each read whole before the write that replaces it.
        unsafe { recolour_blocks(blocks_at, blocks_at, blocks, stage) };
        tail
    };
    let level = Level::best();
    if cfg!(engine_soft_neon) || row.len() < level.recolour_step() * 4 {
        for texel in row.as_chunks_mut::<4>().0 {
            *texel = stage.pixel(*texel);
        }
        return;
    }
    levels::recolour_in_place(level, row, stage);
}

/// # Safety
/// `src` points to `blocks` blocks of readable bytes and `dst` to as many
/// writable ones: the same bytes, or bytes that do not overlap them.
#[cfg(engine_soft_neon)]
#[inline(always)]
unsafe fn recolour_blocks(dst: *mut u8, src: *const u8, blocks: usize, stage: &Recolour) {
    if blocks == 0 {
        return;
    }
    let words = stage.words.as_ptr();
    // SAFETY: the caller's guarantee.
    unsafe {
        if stage.desaturates {
            neon::recolour_desaturated(dst, src, blocks, words);
        } else {
            neon::recolour(dst, src, blocks, words);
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
                        combine_pixel(d, s, combine, clamp);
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

#[cfg(test)]
#[path = "span/level_tests.rs"]
mod level_tests;

#[cfg(test)]
mod run_tests {
    use super::*;

    /// The smallest step there is makes runs of 2^32 pixels, more than a
    /// `usize` of 32 bits holds: the span's length cuts them, and every
    /// pixel is still drawn. From a texel's very start the whole row is
    /// that texel; from its last unit, forwards, one pixel and then the next.
    #[test]
    fn the_smallest_step_draws_the_whole_row() {
        let runs = |u: i64, du: i64, count: usize| {
            let mut left = count;
            let mut runs = Vec::new();
            for length in Stepped::of(u, du, count).lengths() {
                let run = length.min(left);
                runs.push(run);
                left -= run;
                if left == 0 {
                    break;
                }
                assert!(run > 0, "a run of no pixels never ends the row");
            }
            runs
        };
        let start = 7i64 << 32;
        for count in [1, 4, 1280] {
            assert_eq!(runs(start, 1, count), [count]);
            assert_eq!(runs(start + 5, 1, count), [count]);
            // Falling from five units in: six pixels are still that texel.
            let mut falling = vec![count.min(6)];
            falling.extend((count > 6).then(|| count - 6));
            assert_eq!(runs(start + 5, -1, count), falling);
            // Backwards from a texel's start: that pixel, then the one below.
            let mut two = vec![1];
            two.extend((count > 1).then_some(count - 1));
            assert_eq!(runs(start, -1, count), two);
            assert_eq!(runs(start + u32::MAX as i64, 1, count), two);
        }
    }

    /// The runs found from a few pixels, and the runs worked out one at a
    /// time, are the runs walking the row finds: for whole and fractional
    /// enlargements, both directions, any start.
    #[test]
    fn runs_are_the_runs_of_the_row() {
        let walked = |u: i64, du: i64, count: usize| {
            let mut lengths = vec![0usize];
            let (mut at, mut column) = (u, u >> 32);
            for _ in 0..count {
                if at >> 32 != column {
                    column = at >> 32;
                    lengths.push(0);
                }
                *lengths.last_mut().unwrap() += 1;
                at = at.wrapping_add(du);
            }
            lengths
        };
        let one = 1i64 << 32;
        let mut seed = 0x9e37_79b9u32;
        let mut random = |range: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % range
        };
        let (mut uniform, mut whole_numbers) = (0, 0);
        for case in 0..4000 {
            // Steps of 1/2 to 1/9 exactly as fixed point holds them, a bit
            // to either side of them, and anything under a texel.
            let divisor = 2 + random(8) as i64;
            let du = match case % 4 {
                0 => one / divisor,
                1 => one / divisor + random(5) as i64 - 2,
                2 => (one as f64 / (divisor as f64 + random(1000) as f64 / 1000.0)) as i64,
                _ => 1 + random(u32::MAX) as i64,
            };
            let du = if random(2) == 0 { du } else { -du };
            // Anywhere in a texel; now and then exactly on a texel's edge,
            // or a unit to either side of one.
            let u = match case % 5 {
                0 => (1000i64 << 32) + random(3) as i64 - 1,
                _ => (1000i64 << 32) + ((random(u32::MAX) as i64) << 1) + random(3) as i64 - 1,
            };
            let count = 1 + random(1300) as usize;
            let lengths = walked(u, du, count);
            if let Some(found) = Runs::uniform(u, du, count) {
                let mut expected = vec![found.first];
                expected.extend(std::iter::repeat_n(found.length, found.whole));
                if found.last > 0 {
                    expected.push(found.last);
                }
                assert_eq!(expected, lengths, "u {u} du {du} count {count}");
                uniform += 1;
            }
            // Now and then the smallest step there is, either way, which
            // makes one run of the whole row.
            let du = match case % 97 {
                0 => du.signum(),
                _ => du,
            };
            let lengths = walked(u, du, count);
            // Whatever the step, the runs worked out one at a time are the
            // row's, the last of them cut where the row ends.
            let mut left = count;
            let stepped: Vec<usize> = Stepped::of(u, du, count)
                .lengths()
                .map_while(|length| {
                    let run = length.min(left);
                    left -= run;
                    (run > 0).then_some(run)
                })
                .collect();
            assert_eq!(stepped, lengths, "u {u} du {du} count {count}");
            // A whole-number enlargement of a row long enough is found. (Not
            // from a texel's very edge: a third is not a whole number of
            // units, and there the one left over makes one run longer.)
            if case % 4 == 0 && case % 5 != 0 && case % 97 != 0 && count > 4 * divisor as usize {
                assert!(
                    Runs::uniform(u, du, count).is_some(),
                    "u {u} du {du} count {count}"
                );
                whole_numbers += 1;
            }
        }
        assert!(uniform > 1000 && whole_numbers > 500);
    }
}
