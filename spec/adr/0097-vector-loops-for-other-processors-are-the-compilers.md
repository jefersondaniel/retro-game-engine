# 0097. Vector loops for other processors are the compiler's, with AVX2 chosen at run time

- Status: Accepted
- Date: 2026-11-25

## Context

[ADR 0093](0093-the-cpu-renderers-vector-loops-are-neon-assembly-for-32-bit-arm.md)
gives 32-bit ARM its vector loops in assembly no other processor can use,
which left the rest on loops that mostly ran a pixel at a time. With the CPU renderer on desktops
([ADR 0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md)) that
is x86-64. Measured there, a full 720p frame through the colour stage took 7
to 9 ms on one thread. A Rust program is built for the oldest x86-64
processor (SSE2); AVX2, in desktop processors since about 2013, cannot be
assumed at build time without refusing to start on the rest.

## Decision

- The row loops are written once more in a form the compiler vectorises
  (`engine-soft/src/span/wide.rs`): blocks of 16 pixels in fixed arrays, the
  same arithmetic on every byte, no vector instruction in the source. Every
  build runs them but those for `thumbv7neon-*`, which have the assembly.
- On x86-64 each is compiled twice, for the baseline and for AVX2, and the
  copy is chosen at run time with `is_x86_feature_detected!` (`levels.rs`).
  No level in between, no dependency, no build flag for a game to set.
- Hand-written vector instructions are for a loop the compiler does badly
  when measured, and nothing else. There is one: the fixed-point colour
  stage, in AVX2 intrinsics (`x86.rs`). The compiler does not use the
  instruction that is its multiply.
- The single-pixel functions define every loop. Each copy must give their
  bytes, and tests run every copy the processor has against them.
- Whether a loop is vectorised is a measurement: `kernel_bench` times the
  loops at each level beside a pixel at a time (not the reversed and
  in-place forms, which share their block code with the ones it times).

## Consequences

On a 13th-gen Core i5 the loops run 3 to 12 times faster than a pixel at a
time and the slowest full frames went from 7 to 9 ms to about 1 ms. A
compiler update can turn a loop scalar without failing a test; only the
benchmark shows it. The colour stage now has four definitions of one
arithmetic to keep alike: the single-pixel function, the NEON assembly, the
compiler's blocks and the AVX2 intrinsics.
Left as it is: the colour stage without AVX2 (3 to 5 ns a pixel), and 64-bit
ARM and wasm, which get the same source and were not measured
(`spec/backlog.md`, "Software Renderer Vector Loops For Other Processors").
Rejected: building for `x86-64-v3` (a game's build flags are not the
engine's to set), the `multiversion`, `wide` and `pulp` crates (a dependency
in the innermost loops for what a few lines do), `std::simd` (not stable).
