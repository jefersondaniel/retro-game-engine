//! The row loops of `wide.rs`, compiled for each set of vector instructions
//! worth having, and the choice between the copies at run time (ADR 0097).
//!
//! A Rust program is built for the oldest processor it must run on: for
//! x86-64 that is one from 2003, with SSE2's 128-bit vectors and nothing
//! since. AVX2, in every x86-64 desktop processor since about 2013, has
//! 256-bit ones, and for these loops that is close to twice the pixels a
//! step. A game cannot be built for AVX2 without refusing to start on a
//! processor that lacks it, so each loop is compiled twice from the one
//! source: once as the build says, and once inside a function marked for
//! AVX2, which is called only after the processor has said it has it. The
//! compiler vectorises both; nothing here is written in vector instructions.
//!
//! One loop is the exception: the colour stage, which the compiler does at
//! less than a quarter of the speed its arithmetic allows. With AVX2 it runs
//! as vector instructions written by hand (`x86.rs`); without, as the
//! compiler has it.
//!
//! A level between the two (SSSE3, SSE4.1) is not built: it would be a third
//! copy of every loop for processors more than a decade old, which the
//! baseline already serves with vectors.
//!
//! On every other processor there is the one level, the build's own: 64-bit
//! ARM and WebAssembly get `wide.rs` as their compiler vectorises it.
//! 32-bit ARM does not come here for whole blocks at all (`neon.rs`).

#[cfg(target_arch = "x86_64")]
use super::x86;
use super::{wide, Combine};
use crate::shade::Recolour;

/// A set of vector instructions a row loop was compiled for, which this
/// processor has. Made only by [`Level::best`] and [`Level::available`], so
/// holding one is the proof the loop behind it can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level(Instructions);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Instructions {
    /// What the program was built for.
    Baseline,
    #[cfg(target_arch = "x86_64")]
    Avx2,
}

impl Level {
    /// The fastest level this processor has. The standard library asks the
    /// processor once and keeps the answer, so this is a load and a test.
    #[inline(always)]
    pub fn best() -> Self {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            return Self(Instructions::Avx2);
        }
        Self(Instructions::Baseline)
    }

    /// Every level this processor can run, slowest first: for tests and
    /// benchmarks, which must reach the copies `best` does not choose.
    pub fn available() -> Vec<Self> {
        let mut levels = vec![Self(Instructions::Baseline)];
        if Self::best() != levels[0] {
            levels.push(Self::best());
        }
        levels
    }

    /// The shortest row, in pixels, worth handing to `recolour` at this
    /// level: one step of its loop.
    #[inline(always)]
    pub(crate) fn recolour_step(self) -> usize {
        match self.0 {
            Instructions::Baseline => wide::PIXELS,
            #[cfg(target_arch = "x86_64")]
            Instructions::Avx2 => x86::STEP,
        }
    }

    pub fn name(self) -> &'static str {
        match self.0 {
            Instructions::Baseline => "baseline",
            #[cfg(target_arch = "x86_64")]
            Instructions::Avx2 => "avx2",
        }
    }
}

/// A row loop at every level: `$name(level, arguments)` runs `$body`, the
/// loop from `wide.rs`, as compiled for `level`.
macro_rules! at_every_level {
    ($(fn $name:ident($($argument:ident: $type:ty),*) => $body:expr;)*) => {$(
        #[inline(always)]
        pub(crate) fn $name(level: Level, $($argument: $type),*) {
            match level.0 {
                Instructions::Baseline => $body,
                #[cfg(target_arch = "x86_64")]
                Instructions::Avx2 => {
                    // Its own function, so the compiler may use AVX2 in it,
                    // and never inlined into code that may not.
                    #[target_feature(enable = "avx2")]
                    #[inline(never)]
                    fn avx2($($argument: $type),*) {
                        $body
                    }
                    // SAFETY: a `Level` of `Avx2` exists only where the
                    // processor reported AVX2 (`Level::best`).
                    unsafe { avx2($($argument),*) }
                }
            }
        }
    )*};
}

at_every_level! {
    fn over_straight(dst: &mut [u8], src: &[u8]) => wide::over_straight(dst, src);
    fn over_straight_reversed(dst: &mut [u8], src: &[u8]) =>
        wide::over_straight_reversed(dst, src);
    fn over_straight_tinted(dst: &mut [u8], src: &[u8], tint: &[u8; 8]) =>
        wide::over_straight_tinted(dst, src, tint);
    fn combine(dst: &mut [u8], src: &[u8], combine: Combine, clamp: bool) =>
        wide::combine(dst, src, combine, clamp);
    fn multiply_premultiplied(dst: &mut [u8], src: &[u8], by: [u8; 4]) =>
        wide::multiply_premultiplied(dst, src, by);
    fn multiply_premultiplied_in_place(row: &mut [u8], by: [u8; 4]) =>
        wide::multiply_premultiplied_in_place(row, by);
}

/// `recolour` at a level. With AVX2 this is not the compiler's work but the
/// stage written in vector instructions (`x86.rs`), the one loop the
/// compiler vectorises badly.
#[inline(always)]
pub(crate) fn recolour(level: Level, dst: &mut [u8], src: &[u8], stage: &Recolour) {
    assert_eq!(dst.len(), src.len());
    match level.0 {
        Instructions::Baseline => wide::recolour(dst, src, stage),
        #[cfg(target_arch = "x86_64")]
        // SAFETY: a `Level` of `Avx2` exists only where the processor
        // reported AVX2. The rows are as long, and a shared and an
        // exclusive slice do not overlap.
        Instructions::Avx2 => unsafe {
            x86::recolour(dst.as_mut_ptr(), src.as_ptr(), dst.len() / 4, stage)
        },
    }
}

/// `recolour` of a row onto itself, at a level.
#[inline(always)]
pub(crate) fn recolour_in_place(level: Level, row: &mut [u8], stage: &Recolour) {
    match level.0 {
        Instructions::Baseline => wide::recolour_in_place(row, stage),
        #[cfg(target_arch = "x86_64")]
        // SAFETY: as `recolour`; the row is read and written through one
        // pointer, eight pixels read whole before they are written.
        Instructions::Avx2 => unsafe {
            let pixels = row.len() / 4;
            let row = row.as_mut_ptr();
            x86::recolour(row, row, pixels, stage)
        },
    }
}
