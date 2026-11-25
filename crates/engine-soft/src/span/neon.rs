//! The pixel loops as hand-written NEON, for 32-bit ARM: the straight-alpha
//! blend, the fixed-point colour stage (`recolour`), and the blends of a
//! premultiplied row (`combine`).
//!
//! Why assembly: stable Rust has no NEON intrinsics on 32-bit ARM (ADR 0089),
//! and the loop the compiler makes of `over_straight` measured 26 cycles a
//! pixel on a Cortex-A7 with everything in L1. This takes 9, and 5 on sprite
//! content, because each block of eight pixels first looks at its eight source
//! alphas:
//!
//! - all zero: the frame is left alone, never read;
//! - all 255: the source is copied, the frame never read;
//! - otherwise: the full blend, `round((S·a + D·(255 − a)) / 255)` a channel,
//!   with 255 standing in for the source's alpha channel.
//!
//! All three give the bytes the portable loop gives. `pld` asks for source
//! data three cache lines ahead: the A7's own prefetcher does not keep up with
//! a texture read from DRAM, and the request costs nothing when the data is
//! already in cache (measured: 30 cycles a pixel without it, 17 with).
//!
//! Registers: the texels of a block are held as four planes (`vld4`): d0 = red,
//! d1 = green, d2 = blue, d3 = alpha. d8 to d15 are callee-saved; the loops
//! that use them say so. A `q` register is two `d` registers (`q8` is `d16`
//! and `d17`), which is why the loops below name some of each.
//!
//! Every loop gives the bytes of its portable counterpart in `span.rs` or
//! `shade.rs`; the tests compare them, on an ARM machine.

use core::arch::asm;

/// Pixels in a block.
pub(super) const BLOCK_PIXELS: usize = 8;

/// The block loop. `load` reads eight source pixels into d0 to d3 and steps
/// the source pointer; `tint` may then change them; `operands` adds what those
/// need to the registers the loop itself uses.
macro_rules! over_straight_blocks {
    (
        dst: $dst:expr, src: $src:expr, blocks: $blocks:expr,
        setup: [$($setup:literal),*],
        load: [$($load:literal),+],
        tint: [$($tint:literal),*],
        operands: { $($operands:tt)* }
    ) => {
        asm!(
            $($setup,)*
            "vmov.i8 d31, #255",
            "2:",
            $($load,)+
            $($tint,)*
            // The eight alphas as two words: all zero, all ones, or mixed.
            "vmov {lo}, {hi}, d3",
            "orrs {t}, {lo}, {hi}",
            "beq 4f",
            "and {t}, {lo}, {hi}",
            "adds {t}, {t}, #1",
            "beq 3f",
            "vld4.8 {{d4, d5, d6, d7}}, [{dst}]",
            "vmvn d16, d3",
            "vmull.u8 q9, d0, d3",
            "vmull.u8 q10, d1, d3",
            "vmull.u8 q11, d2, d3",
            "vmull.u8 q12, d31, d3",
            "vmlal.u8 q9, d4, d16",
            "vmlal.u8 q10, d5, d16",
            "vmlal.u8 q11, d6, d16",
            "vmlal.u8 q12, d7, d16",
            // round(t / 255) = (t + 128 + ((t + 128) >> 8)) >> 8
            "vrshr.u16 q13, q9, #8",
            "vrshr.u16 q14, q10, #8",
            "vraddhn.i16 d0, q9, q13",
            "vrshr.u16 q13, q11, #8",
            "vraddhn.i16 d1, q10, q14",
            "vrshr.u16 q14, q12, #8",
            "vraddhn.i16 d2, q11, q13",
            "vraddhn.i16 d3, q12, q14",
            "3:",
            "vst4.8 {{d0, d1, d2, d3}}, [{dst}]",
            "4:",
            "add {dst}, {dst}, #32",
            "subs {n}, {n}, #1",
            "bne 2b",
            src = inout(reg) $src => _,
            dst = inout(reg) $dst => _,
            n = inout(reg) $blocks => _,
            lo = out(reg) _,
            hi = out(reg) _,
            t = out(reg) _,
            $($operands)*
            out("q0") _, out("q1") _, out("q2") _, out("q3") _,
            out("q8") _, out("q9") _, out("q10") _, out("q11") _,
            out("q12") _, out("q13") _, out("q14") _, out("q15") _,
            options(nostack),
        )
    };
}

/// Blend `blocks` blocks of eight pixels from `src` over `dst`.
///
/// # Safety
/// `blocks` is not zero, and `dst` and `src` each point to `blocks * 32`
/// bytes, valid for writing and for reading.
#[inline(never)]
pub(super) unsafe fn over_straight(dst: *mut u8, src: *const u8, blocks: usize) {
    over_straight_blocks!(
        dst: dst, src: src, blocks: blocks,
        setup: [],
        load: ["pld [{src}, #192]", "vld4.8 {{d0, d1, d2, d3}}, [{src}]!"],
        tint: [],
        operands: {}
    );
}

/// `over_straight` reading the source right to left, a mirrored sprite:
/// `src_end` is one past the last source byte, and the first frame pixel
/// takes the last source pixel.
///
/// # Safety
/// As `over_straight`, with the `blocks * 32` source bytes ending at
/// `src_end`.
#[inline(never)]
pub(super) unsafe fn over_straight_reversed(dst: *mut u8, src_end: *const u8, blocks: usize) {
    over_straight_blocks!(
        dst: dst, src: src_end, blocks: blocks,
        setup: [],
        load: [
            "sub {src}, {src}, #32",
            "pld [{src}, #-192]",
            "vld4.8 {{d0, d1, d2, d3}}, [{src}]",
            // Each plane holds eight bytes: reversing them reverses the pixels.
            "vrev64.8 d0, d0",
            "vrev64.8 d1, d1",
            "vrev64.8 d2, d2",
            "vrev64.8 d3, d3"
        ],
        tint: [],
        operands: {}
    );
}

/// `over_straight` of texels that are first multiplied by a colour and have
/// a colour added: `tint` points to eight bytes, the multiplier for R, G, B
/// and A, then the amount added to R, G, B and a fourth byte that is not
/// used. Each texel becomes `min(255, round(C·m / 255) + add)` with alpha
/// `round(A·m / 255)`, then blends as an untinted one. This is a layer's tint,
/// fade or flash.
///
/// The multipliers and addends sit in d8 to d14, which are callee-saved: they
/// are named as clobbered, so the compiler saves them.
///
/// # Safety
/// As `over_straight`, and `tint` points to eight readable bytes.
#[inline(never)]
pub(super) unsafe fn over_straight_tinted(
    dst: *mut u8,
    src: *const u8,
    blocks: usize,
    tint: *const u8,
) {
    over_straight_blocks!(
        dst: dst, src: src, blocks: blocks,
        setup: [
            // One byte to every lane of each register.
            "vld4.8 {{d8[], d9[], d10[], d11[]}}, [{tint}]!",
            "vld4.8 {{d12[], d13[], d14[], d15[]}}, [{tint}]"
        ],
        load: ["pld [{src}, #192]", "vld4.8 {{d0, d1, d2, d3}}, [{src}]!"],
        tint: [
            "vmull.u8 q9, d0, d8",
            "vmull.u8 q10, d1, d9",
            "vmull.u8 q11, d2, d10",
            "vmull.u8 q12, d3, d11",
            "vrshr.u16 q13, q9, #8",
            "vrshr.u16 q14, q10, #8",
            "vraddhn.i16 d0, q9, q13",
            "vrshr.u16 q13, q11, #8",
            "vraddhn.i16 d1, q10, q14",
            "vrshr.u16 q14, q12, #8",
            "vraddhn.i16 d2, q11, q13",
            "vraddhn.i16 d3, q12, q14",
            "vqadd.u8 d0, d0, d12",
            "vqadd.u8 d1, d1, d13",
            "vqadd.u8 d2, d2, d14"
        ],
        operands: {
            tint = inout(reg) tint => _,
            out("q4") _, out("q5") _, out("q6") _, out("q7") _,
        }
    );
}

/// The block loop of the colour stage: `shade::Recolour::pixel` for eight
/// texels at a time, from `src` to `dst`, which may be the same row.
///
/// d4 to d6 hold the multipliers (a multiply by one lane of a register needs
/// that register to be d0 to d7), q8 to q10 the amounts added, q11 the clamp.
/// A block: q12 to q14 are R, G and B with six fractional bits, q15 is alpha
/// with seven, q1 alpha as Q15. `desaturate` runs between widening and the
/// multiplies and may use q0 and what `operands` names.
macro_rules! recolour_blocks {
    (
        dst: $dst:expr, src: $src:expr, blocks: $blocks:expr, words: $words:expr,
        desaturate: [$($desaturate:literal),*],
        operands: { $($operands:tt)* }
    ) => {
        asm!(
            "vld1.16 {{d4, d5, d6}}, [{words}]!",
            "vld1.16 {{d16[], d17[]}}, [{words}]!",
            "vld1.16 {{d18[], d19[]}}, [{words}]!",
            "vld1.16 {{d20[], d21[]}}, [{words}]!",
            "vld1.16 {{d22[], d23[]}}, [{words}]",
            "2:",
            "pld [{src}, #192]",
            "vld4.8 {{d0, d1, d2, d3}}, [{src}]!",
            "vshll.u8 q12, d0, #6",
            "vshll.u8 q13, d1, #6",
            "vshll.u8 q14, d2, #6",
            "vshll.u8 q15, d3, #7",
            "vshr.u8 d0, d3, #1",
            "vaddw.u8 q1, q15, d0",
            $($desaturate,)*
            // Multiply, add, clamp to one.
            "vqrdmulh.s16 q12, q12, d4[0]",
            "vqrdmulh.s16 q13, q13, d4[1]",
            "vqrdmulh.s16 q14, q14, d4[2]",
            "vqadd.s16 q12, q12, q8",
            "vqadd.s16 q13, q13, q9",
            "vqadd.s16 q14, q14, q10",
            "vmin.s16 q12, q12, q11",
            "vmin.s16 q13, q13, q11",
            "vmin.s16 q14, q14, q11",
            // Alpha times the tint's and the blend's weights, for the colour
            // (q0) and for the alpha written (q15).
            "vqrdmulh.s16 q0, q1, d4[3]",
            "vqrdmulh.s16 q15, q15, d5[0]",
            "vqrdmulh.s16 q12, q12, q0",
            "vqrdmulh.s16 q13, q13, q0",
            "vqrdmulh.s16 q14, q14, q0",
            // To bytes; a negative colour becomes zero here.
            "vqrshrun.s16 d0, q12, #6",
            "vqrshrun.s16 d1, q13, #6",
            "vqrshrun.s16 d2, q14, #6",
            "vqrshrun.s16 d3, q15, #7",
            "vst4.8 {{d0, d1, d2, d3}}, [{dst}]!",
            "subs {n}, {n}, #1",
            "bne 2b",
            src = inout(reg) $src => _,
            dst = inout(reg) $dst => _,
            n = inout(reg) $blocks => _,
            words = inout(reg) $words => _,
            $($operands)*
            out("q0") _, out("q1") _, out("q2") _, out("q3") _,
            out("q8") _, out("q9") _, out("q10") _, out("q11") _,
            out("q12") _, out("q13") _, out("q14") _, out("q15") _,
            options(nostack),
        )
    };
}

/// The colour stage for `blocks` blocks of eight straight-alpha texels.
/// `words` is `shade::Recolour::words`.
///
/// # Safety
/// `blocks` is not zero; `src` points to `blocks * 32` readable bytes and
/// `dst` to as many writable ones, the same bytes or bytes that do not
/// overlap them; `words` points to sixteen `i16`.
#[inline(never)]
pub(super) unsafe fn recolour(dst: *mut u8, src: *const u8, blocks: usize, words: *const i16) {
    recolour_blocks!(
        dst: dst, src: src, blocks: blocks, words: words,
        desaturate: [],
        operands: {}
    );
}

/// `recolour` for a draw that desaturates: each colour moves toward the
/// texel's luma first. q4 is callee-saved and named as clobbered.
///
/// # Safety
/// As `recolour`.
#[inline(never)]
pub(super) unsafe fn recolour_desaturated(
    dst: *mut u8,
    src: *const u8,
    blocks: usize,
    words: *const i16,
) {
    recolour_blocks!(
        dst: dst, src: src, blocks: blocks, words: words,
        desaturate: [
            // q0 = luma
            "vqrdmulh.s16 q0, q12, d5[1]",
            "vqrdmulh.s16 q4, q13, d5[2]",
            "vqadd.s16 q0, q0, q4",
            "vqrdmulh.s16 q4, q14, d5[3]",
            "vqadd.s16 q0, q0, q4",
            // c += (luma - c) * amount
            "vqsub.s16 q4, q0, q12",
            "vqrdmulh.s16 q4, q4, d6[0]",
            "vadd.i16 q12, q12, q4",
            "vqsub.s16 q4, q0, q13",
            "vqrdmulh.s16 q4, q4, d6[0]",
            "vadd.i16 q13, q13, q4",
            "vqsub.s16 q4, q0, q14",
            "vqrdmulh.s16 q4, q4, d6[0]",
            "vadd.i16 q14, q14, q4"
        ],
        operands: { out("q4") _, }
    );
}

/// The block loop that combines a premultiplied source row with the frame.
///
/// A block whose eight pixels are all zero is skipped without reading the
/// frame: zero colour and zero alpha change nothing in any of these blends.
/// (Zero alpha alone is not enough: with blend weights a pixel can have
/// colour and no alpha.) `clamp` limits the source colour to its alpha;
/// `opaque` may jump to `3:`, which stores the source as it is; `blend` turns
/// the frame's planes in d4 to d7 into the result, with the source in d0 to
/// d3 and `255 - alpha` in d16.
macro_rules! combine_blocks {
    (
        dst: $dst:expr, src: $src:expr, blocks: $blocks:expr,
        clamp: [$($clamp:literal),*],
        opaque: [$($opaque:literal),*],
        blend: [$($blend:literal),+]
    ) => {
        asm!(
            "2:",
            "pld [{src}, #192]",
            "vld4.8 {{d0, d1, d2, d3}}, [{src}]!",
            $($clamp,)*
            "vorr d16, d0, d1",
            "vorr d17, d2, d3",
            "vorr d16, d16, d17",
            "vmov {lo}, {hi}, d16",
            "orrs {t}, {lo}, {hi}",
            "beq 4f",
            $($opaque,)*
            "vld4.8 {{d4, d5, d6, d7}}, [{dst}]",
            "vmvn d16, d3",
            $($blend,)+
            "vst4.8 {{d4, d5, d6, d7}}, [{dst}]",
            "b 4f",
            "3:",
            "vst4.8 {{d0, d1, d2, d3}}, [{dst}]",
            "4:",
            "add {dst}, {dst}, #32",
            "subs {n}, {n}, #1",
            "bne 2b",
            src = inout(reg) $src => _,
            dst = inout(reg) $dst => _,
            n = inout(reg) $blocks => _,
            lo = out(reg) _,
            hi = out(reg) _,
            t = out(reg) _,
            out("q0") _, out("q1") _, out("q2") _, out("q3") _,
            out("q8") _, out("q9") _, out("q10") _, out("q11") _,
            out("q12") _, out("q13") _, out("q14") _, out("q15") _,
            options(nostack),
        )
    };
}

/// One blend of `combine_blocks!` as two functions: the row as it is, and the
/// row limited to its alpha first (a premultiplied texture read in place).
macro_rules! combine_functions {
    (
        $(#[$doc:meta])*
        $name:ident, $clamped:ident,
        opaque: [$($opaque:literal),*],
        blend: [$($blend:literal),+]
    ) => {
        $(#[$doc])*
        ///
        /// # Safety
        /// `blocks` is not zero, and `dst` and `src` each point to
        /// `blocks * 32` bytes, valid for writing and for reading, that do
        /// not overlap.
        #[inline(never)]
        pub(super) unsafe fn $name(dst: *mut u8, src: *const u8, blocks: usize) {
            combine_blocks!(
                dst: dst, src: src, blocks: blocks,
                clamp: [],
                opaque: [$($opaque),*],
                blend: [$($blend),+]
            );
        }

        /// The same, with the source colour limited to its alpha first.
        ///
        /// # Safety
        /// As the unclamped function.
        #[inline(never)]
        pub(super) unsafe fn $clamped(dst: *mut u8, src: *const u8, blocks: usize) {
            combine_blocks!(
                dst: dst, src: src, blocks: blocks,
                clamp: ["vmin.u8 d0, d0, d3", "vmin.u8 d1, d1, d3", "vmin.u8 d2, d2, d3"],
                opaque: [$($opaque),*],
                blend: [$($blend),+]
            );
        }
    };
}

combine_functions!(
    /// `Cs + Cd·(1 − As)`, saturating. A block of fully opaque pixels is the
    /// source, and the frame is not read.
    combine_over, combine_over_clamped,
    opaque: [
        "vmov {lo}, {hi}, d3",
        "and {t}, {lo}, {hi}",
        "adds {t}, {t}, #1",
        "beq 3f"
    ],
    blend: [
        "vmull.u8 q9, d4, d16",
        "vmull.u8 q10, d5, d16",
        "vmull.u8 q11, d6, d16",
        "vmull.u8 q12, d7, d16",
        "vrshr.u16 q13, q9, #8",
        "vrshr.u16 q14, q10, #8",
        "vraddhn.i16 d4, q9, q13",
        "vrshr.u16 q13, q11, #8",
        "vraddhn.i16 d5, q10, q14",
        "vrshr.u16 q14, q12, #8",
        "vraddhn.i16 d6, q11, q13",
        "vraddhn.i16 d7, q12, q14",
        "vqadd.u8 d4, d4, d0",
        "vqadd.u8 d5, d5, d1",
        "vqadd.u8 d6, d6, d2",
        "vqadd.u8 d7, d7, d3"
    ]
);

combine_functions!(
    /// `Cs + Cd`, saturating; alpha as `combine_over`.
    combine_add, combine_add_clamped,
    opaque: [],
    blend: [
        "vmull.u8 q12, d7, d16",
        "vqadd.u8 d4, d4, d0",
        "vqadd.u8 d5, d5, d1",
        "vrshr.u16 q14, q12, #8",
        "vqadd.u8 d6, d6, d2",
        "vraddhn.i16 d7, q12, q14",
        "vqadd.u8 d7, d7, d3"
    ]
);

combine_functions!(
    /// `Cd − Cs`, saturating; alpha as `combine_over`.
    combine_subtract, combine_subtract_clamped,
    opaque: [],
    blend: [
        "vmull.u8 q12, d7, d16",
        "vqsub.u8 d4, d4, d0",
        "vqsub.u8 d5, d5, d1",
        "vrshr.u16 q14, q12, #8",
        "vqsub.u8 d6, d6, d2",
        "vraddhn.i16 d7, q12, q14",
        "vqadd.u8 d7, d7, d3"
    ]
);

combine_functions!(
    /// `Cd·min(1, Cs + 1 − As)`; alpha as `combine_over`.
    combine_multiply, combine_multiply_clamped,
    opaque: [],
    blend: [
        "vqadd.u8 d28, d0, d16",
        "vqadd.u8 d29, d1, d16",
        "vqadd.u8 d30, d2, d16",
        "vmull.u8 q9, d4, d28",
        "vmull.u8 q10, d5, d29",
        "vmull.u8 q11, d6, d30",
        "vmull.u8 q12, d7, d16",
        "vrshr.u16 q13, q9, #8",
        "vraddhn.i16 d4, q9, q13",
        "vrshr.u16 q13, q10, #8",
        "vraddhn.i16 d5, q10, q13",
        "vrshr.u16 q13, q11, #8",
        "vraddhn.i16 d6, q11, q13",
        "vrshr.u16 q13, q12, #8",
        "vraddhn.i16 d7, q12, q13",
        "vqadd.u8 d7, d7, d3"
    ]
);
