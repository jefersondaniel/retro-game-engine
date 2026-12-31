# 0109. Weighted blends and solid palettes have shader programs of their own

- Status: Accepted
- Date: 2026-12-30
- Amends: [0086](0086-untinted-shader-programs.md) (which batches draw untinted, and how many programs there are)

## Context

ADR 0086 gave batches with no tint a program without the tint math, but only
when their blend scales the source by exactly one. `AlphaSrcDst` with other
weights kept the general program, although its tint is still one: only the
source scale isn't. Games draw whole-screen fog, light and shadow layers that
way, so the pictures that cover the most pixels took the longest program.

Every straight color is also multiplied by its alpha. Colors of a palette are
mostly opaque or fully transparent, and for those the product is the color
itself.

A fight with four large palette layers, two of them weighted, painting about
3.7 screens a frame at 960x540 on a Utgard-class tile-based GPU (fp16-only
fragment stage), measured with the programs edited in place:

| Fragment programs | Frames per second |
|---|---|
| As in ADR 0086 | 47.3 |
| Weighted batches without the tint math | 54.3 |
| And solid palettes without the product | 58.9 |

## Decision

- `ShaderVariant::weighted` is an untinted program that multiplies its output
  by `u_source_scale`. `Batch::program` picks it for an untinted batch whose
  blend lowers to a source scale other than one. The other conditions of
  ADR 0086 stay.
- `ShaderVariant::solid` is an untinted palette program that writes the
  palette's color as it is, or times `u_source_scale` when weighted.
- A palette row is solid when each of its colors has an alpha of 255 or is
  zero in all four channels. `PalettePageTexture::solid_rows` says which rows
  of a page are, kept as rows are written. A palette color whose alpha is 0
  is stored as zero, so a color the game left behind a transparent index
  doesn't make its row any less solid; it drew nothing before either.
- A batch is solid when every row it draws through is. As with a tint, one
  row that isn't takes the whole batch off the program and never splits it.
- The multiplications left are done in the general program's order, so each
  rounds as it does there.
- Untinted programs still compile when a batch first asks for them, and a
  driver that refuses one still draws with its general twin
  (`ShaderVariant::general_twin`).

## Consequences

- Up to 20 programs compile on demand instead of 8 (36 in all). A game only
  compiles those it draws with, each once until the host makes its renderer
  again, as after a lost context or a graphics reset.
- A picture blended with weights used to draw with a program compiled at
  start. The first one of its kind now compiles its program in the frame that
  draws it, a one-time stall as for any untinted program (ADR 0086).
- `PalettePageTexture` has a new public field. A host outside this repository
  that builds one itself gives it the default, no solid rows, which draws the
  same. One that sets `u_source_scale` itself asks
  `ShaderVariant::scales_source` whether a program has it.
- Hosts that don't use `engine-gl`'s programs, such as the CPU renderer and
  the PlayStation Vita, are unchanged.
- The host conformance fixture draws each kind of texture with and without
  weights, and the libretro smoke checks that every new program drew and that
  every capture matches the general programs' bit for bit.
