//! The straight-alpha blend as hand-written NEON, for 32-bit ARM.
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
//! d1 = green, d2 = blue, d3 = alpha. d8 to d15 are callee-saved; only the
//! tinted loop uses them, and says so.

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
