# Indexed Sprite Measurements

Measurements behind [ADR 0030](../adr/0030-gpu-palettes-atlases-and-large-images.md)
(GPU palettes, index atlases, tiles, resident budget), taken on 2026-10-30 with
`tools/indexed-sprite-bench` on three low-end Android devices:

| Device | GPU | Notes |
|---|---|---|
| Fire TV Stick (AFTT) | Mali-450 MP (Utgard) | GLES 2.0, fp16-only fragment shaders, Android 5.1 (API 22) |
| Samsung SM-J260M | Mali-T720 (Midgard) | 900 MB RAM, armeabi-v7a, API 27 |
| Moto E5 Play | Adreno 308 | fragment `highp`, API 27 |

The data was a real 281-sprite indexed character set (26.3 Mpx, 8 palettes),
real stages with 3200x1072 and 3200x328 sprites, and HUD sets of 36 to 51
pieces with 20 to 26 palettes. The data itself stays outside the repository.
Rerun with the bench's README; `scene` and `engine` modes need three dumps.

## Before the change (ADR 0012, CPU palettes)

- Conversion: the per-pixel float conversion ran at 18 Mpx/s (1.5 s per
  palette for the character set). A 256-entry lookup table ran at 152 to
  220 Mpx/s on the three devices.
- Memory: the character set held 100 MiB of RGBA per palette, mirrored on the
  CPU, plus 25 MiB of indices. Trimming transparent margins saved nothing on
  data that was already cropped.
- Upload: about 2 to 4 ms per MiB. A 3200x1072 stage sprite cost about 95 ms
  the first time it was shown as RGBA8 (35 ms of conversion with the table,
  60 to 77 ms of upload and first draw) and 19 to 22 ms as an index texture.
- Residency over 60 s of two players replaying the set's animations
  (simulated): a two-frame grace uploaded 12 MiB/s (about 33 uploads/s). A
  byte-budget LRU instead uploaded 4.9 MiB/s with 64 MiB of RGBA, 0.46 MiB/s
  with 16 MiB of index textures, and 0.35 MiB/s with 32 MiB. Atlas pages are
  evicted whole: under a 64 MiB LRU the character set's RGBA pages thrashed
  (265 MiB/s), while its index pages fit a 32 MiB budget (0.53 MiB/s).

## Shader and layout comparisons

Medians of 5 runs; whole frames (stage, two characters, 31 to 40 HUD pieces)
drawn 1:1. Fire TV / Moto / J2.

- The engine's sprite shader was the largest cost on every GPU: its
  ColorTransform math took a frame from 2.6 / 3.7 / 8.0 ms (texture fetch
  only, RGBA texture per sprite) to 6.5 / 7.3 / 12.1 ms, and its computed
  coordinate added 0.6 to 1.8 ms more. At `mediump` (fp16 on Mali and Adreno)
  the computed coordinate also sampled wrong texels in textures wider than
  about 2048; sampling the varying directly matched pixel for pixel.
- A palette lookup added 15 to 50% over a plain fetch (0.4 to 2.2 ms), less
  when the ColorTransform math dominated. On Utgard it drew identical pixels
  and was not slow as long as the coordinate came straight from a varying.
- One shared palette texture rewritten between draws was the slow design on
  every GPU (9.7 / 6.3 / 13.3 ms against 3.0 / 5.0 / 9.3 ms with a texture per
  palette); on Utgard it cost 3.3 times as much. Palettes need their own
  textures or atlas rows, never rewritten while a frame uses them.
- A texture per sprite took 35 to 49 draws. Atlases were the fastest layout
  on all three: 300 separate small sprites cost 13 / 17 / 29 ms against
  11 to 12 / 8 to 14 / 12 to 20 ms in atlas pages. A fixed 2048x2048 RGBA page
  for a few HUD pieces held 16 MiB for 2 MiB of sprites.
- RGBA5551 was no faster to draw than RGBA8 and lost color depth.

## The engine after each step

Bench `engine` mode: the engine's own renderer (`engine_core::Renderer` and
`engine_glow::GlowRenderer`), the whole scene letterboxed from 1280x720 into
960x540, 600 frames. Fire TV / J2 / Moto.

| Step | Variant creation | Median frame | Worst frame | Draws | Uploads |
|---|---|---|---|---|---|
| CPU palettes, shader variants | 6334 / 4916 / 5219 ms | 4.5 / 10.3 / 8.5 ms | 38 / 75 / 47 ms | 44 | 28.8/s (4.3/s deferred) |
| GPU palette lookup | 708 / 429 / 466 ms | 5.2 / 13.0 / 9.7 ms | 18 / 17 / 12 ms | 44 | 28.6/s |
| Index atlas pages | 669 / 550 / 565 ms | 4.3 / 10.7 / 8.3 ms | 42 / 31 / 24 ms | 17 | 0.9/s |

- The GPU palette lookup drew output identical to the CPU path on all three
  GPUs (same last-frame hashes).
- The atlas's worst frames are its pages uploading in the first frames under
  the 8 MiB/frame upload budget (1.2 deferred draws/s over the run).
- With the maximum texture size capped at 2048 (`BENCH_MAX_TEXTURE`), the two
  stage sprites draw as two tiles each (two more draws) at the same frame
  times; 1.5 to 4% of pixels differ from the untiled frame, all
  nearest-sampling ties at the 0.75 scale, with no visible seam.
- The resident budget (64 MiB) evicts nothing in this scene: its working set
  is a few always-drawn atlas pages and the stage textures.
