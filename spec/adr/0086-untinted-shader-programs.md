# 0086. Batches with no tint draw with untinted shader programs

- Status: Accepted
- Date: 2026-11-22
- Amended by: [0109](0109-weighted-and-solid-palette-programs.md) (weighted blends draw untinted too, and solid palettes have a shorter program)
- Amends: [0032](0032-premultiplied-blending-and-color-transforms.md) (its "no new shader variant")

## Context

After its texture reads, the fixed fragment shader always tints:
`clamp(sampled * v_color, 0, 1)`, then the premultiplied output scaled by
`u_source_scale` (ADR 0032). GPU time per frame on a Utgard-class tile-based GPU
(fp16-only fragment stage) in a browser, drawing a 1512x720 canvas, measured
by editing the shader in the page:

| Fragment shader | Menu scene | Busy scene |
|---|---|---|
| As it is | 15–18 ms | 21–24 ms |
| Same math, tint from a uniform instead of the varying | 14–16 ms | 19–20 ms |
| Reads, then `vec4(sampled.rgb * sampled.a, sampled.a) * v_color` | 14–15 ms | 18–20 ms |
| Reads, then `vec4(sampled.rgb * sampled.a, sampled.a)` only | 11 ms | 14–16 ms |
| Blending disabled | no gain | no gain |

The tint costs about a third of the GPU time wherever it runs, however it is
supplied, so it can only be saved where it is skipped. Most of what a 2D game
draws (backgrounds, HUD, sprites at rest) has a white tint and no weights,
where the math is the identity. Godot's GLES3 canvas renderer
(`rasterizer_canvas_gles3.cpp`, Godot `67421f3`) likewise picks a shader
specialization per batch, such as one without lighting for batches no light
reaches, and `ShaderGLES3::version_bind_shader` compiles one the first time a
batch binds it.

## Decision

- `ShaderVariant::untinted` is a program with no color varying and no
  `u_source_scale` or `u_layer_multiply`. After the same texture reads
  (palette, repeat and seam ones included) it writes
  `vec4(sampled.rgb * sampled.a, sampled.a)`, or for premultiplied textures
  `vec4(clamp(sampled.rgb, 0, sampled.a), sampled.a)`. It never has
  `color_effects`. The vertex layout and attribute locations don't change.
- A batch draws with it (`Batch::program`) only when every vertex color it
  wrote is exactly `(1, 1, 1, 1)` and every vertex's `w` exactly 1 (a mesh
  in perspective, ADR 0058, interpolates even a constant color as
  `interp(c/w) / interp(1/w)`, which fp16 hardware need not return as
  exactly 1.0), none of its primitives has a color transform, it draws
  (prewarm batches, which draw nothing, keep the general program), its blend lowers to a source scale of exactly `SourceScale::ONE`
  (every mode but `AlphaSrcDst` with weights other than (1, 0)), and its
  layer color this frame multiplies by exactly white and adds, greys and
  inverts nothing. Like the color effects upgrade, one tinted primitive takes
  the whole batch off it: a tint never splits a batch or adds a draw. The
  layer color is read at submission, so a fading layer draws with the general
  program for those frames without rebuilding its run.
- Under those conditions the general program computes the same values:
  a sampled color is already within 0..1, so the clamp returns it, and
  multiplying by 1.0 is exact in every float format. The premultiplied
  branch's divisor `max(alpha, 1)` is 1 and its clamp to alpha remains.
- Hosts compile the general programs at startup and an untinted one when a
  batch first asks for it (`ShaderVariant::compiles_at_startup`), so startup
  compiles 16 programs as before. If the driver refuses an untinted program,
  its general twin draws instead, for the rest of the context, and any GL
  error the refusal left is read off then, so a later upload's error check
  doesn't fail the frame.

## Consequences

- Up to 8 more programs per context (24 in all), each compiled during the
  frame that first needs it: on slow devices a one-time stall of tens of
  milliseconds per variant, in the first frame that draws each kind of
  texture untinted.
- Untinted and tinted batches in turn switch programs. The planning bench's
  busy scene draws 22 of its 31 batches untinted and switches programs 14
  times per frame instead of 3.
- The values are the same where the interpolated color is exactly 1.0, as a
  constant varying is on GPUs that interpolate it in plane form. A GPU that
  interpolated it inexactly would put the general program, not the untinted
  one, off the exact result.
- The libretro smoke compares every capture of the host conformance fixture
  drawn with untinted programs and with the general ones, bit for bit.
