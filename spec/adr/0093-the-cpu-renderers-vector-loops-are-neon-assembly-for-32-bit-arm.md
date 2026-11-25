# 0093. The CPU renderer's vector loops are NEON assembly for 32-bit ARM

- Status: Accepted
- Date: 2026-11-24
- Amends: [0089](0089-32-bit-arm-builds-assume-neon.md) (engine code may hold NEON assembly, selected by the target's name)

## Context

`engine-soft` ([ADR 0092](0092-a-cpu-renderer-and-a-host-for-gpu-less-sticks.md))
spends its time in a few pixel loops, and the processor it was written for
is a 32-bit Cortex-A7. Stable Rust has no NEON intrinsics for 32-bit ARM and
never sets `cfg(target_feature = "neon")` there
([ADR 0089](0089-32-bit-arm-builds-assume-neon.md)), which for that reason
said engine code gets NEON only through the compiler and that no code
selects on it. What the compiler made of the blend loop on its own measured
three to five times slower than NEON written by hand. Inline assembly is
stable.

## Decision

In `engine-soft`, and nowhere else, the loops that matter are written in
Thumb-2 NEON with `core::arch::asm!`, in `crates/engine-soft/src/span/neon.rs`:
the straight-alpha blend, forwards and reversed; the tinted blend; the
fixed-point colour stage, with and without desaturation; and the
premultiplied Over, Add, Subtract and Multiply, each plain and clamped.
(Replace stays in portable Rust.) They are built only for `thumbv7neon-*`
targets: `build.rs` sets `cfg(engine_soft_neon)` from the target's name,
which is the one thing that says NEON may be assumed, and the code selects
on that. Each has a single-pixel function in portable Rust that defines its
bytes and finishes a row after the last whole block; tests compare the two.

## Consequences

This assembly is for 32-bit ARM alone. 64-bit ARM has NEON but cannot
assemble this file: the instruction syntax differs. What every other
processor runs is
[ADR 0097](0097-vector-loops-for-other-processors-are-the-compilers.md). The
comparison of the assembly with the single-pixel functions only runs the
assembly on the processor it is for, so those tests mean something only when
run on a device. The single-pixel functions, this assembly and the loops of
0097 are definitions of one arithmetic that have to be kept alike.
