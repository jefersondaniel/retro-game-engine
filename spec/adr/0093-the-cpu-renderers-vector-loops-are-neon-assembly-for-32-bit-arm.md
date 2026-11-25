# 0093. The CPU renderer's vector loops are NEON assembly for 32-bit ARM

- Status: Accepted
- Date: 2026-11-24

## Context

`engine-soft` ([ADR 0092](0092-an-experimental-cpu-renderer-and-a-host-for-gpu-less-sticks.md))
spends its time in a few pixel loops, and the processor it was written for
is a 32-bit Cortex-A7. Stable Rust has no NEON intrinsics for 32-bit ARM and
never sets `cfg(target_feature = "neon")` there
([ADR 0089](0089-32-bit-arm-builds-assume-neon.md)); what the compiler made
of the blend loop on its own measured three to five times slower than NEON
written by hand. Inline assembly is stable.

## Decision

The loops that matter (the straight-alpha blend, the tinted blend, the
fixed-point colour stage, the premultiplied blend modes) are written in
Thumb-2 NEON with `core::arch::asm!`, in `crates/engine-soft/src/span/neon.rs`,
and built only for `thumbv7neon-*` targets: `build.rs` sets
`cfg(engine_soft_neon)` from the target's name, which is the one thing that
says NEON may be assumed. Each has a portable Rust twin that every other
target runs, and that gives the same bytes; tests compare the two.

## Consequences

Only 32-bit ARM gets vector loops written for it. 64-bit ARM, x86-64 and
wasm run the portable loops, vectorised or not as the compiler sees fit,
which has not been measured on any of them: 64-bit ARM cannot assemble this
file, and those targets have stable intrinsics and need no assembly. The
comparison of a vector loop with its twin only runs the vector one on the
processor it is for, so these tests mean something only when run on a
device. Both are in `spec/backlog.md` ("Software Renderer Vector Loops For
Other Processors").
