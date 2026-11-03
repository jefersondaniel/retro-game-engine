# GPU Reference: Qualcomm Adreno, Imagination PowerVR, and Apple GPUs

Practical notes for renderer decisions on a batched 2D sprite renderer (GLES2 /
WebGL1 baseline, one shared vertex and index buffer, `GL_STREAM_DRAW`,
`glBufferSubData`, many `glDrawElements`). Arm Mali is covered separately in
`gpu-mali.md`. Research date: 2026-11-03.

**Evidence labels.** Every important claim carries one:

- **documented**: the GPU or OS vendor says so.
- **source-verified**: I read the driver code. All driver code here is open
  (Mesa, Linux, KGSL). It proves how *that* driver behaves, not how the
  proprietary Android or iOS driver behaves.
- **measured**: someone published numbers, or a database records the value.
- **reported**: another project states it in a comment or issue without numbers.
  Weaker than the others, and not one of the labels you asked for; I added it
  so that anecdotes are not dressed up as measurements.
- **inferred**: my reasoning. Not fact.

**Pinned revisions.**

| Repo | Commit | Path shorthand |
|---|---|---|
| Mesa | `edd24d050c7712227ab547a9e3bdac60f5ecbf42` | `fd/` = `src/gallium/drivers/freedreno/` |
| Linux | `6628e7d4c6b25c8d18f1345e3a20d21829aae7e4` | `drivers/gpu/drm/msm/adreno/` |
| KGSL (LineageOS msm8953 kernel) | `dbe33d8d742974d65b20971bcb91dee26ea56892` | `drivers/gpu/msm/` |
| Skia | `942afe3464d65a6e3c862b09187784acef21748b` | `src/gpu/ganesh/gl/` |
| Chromium | `b80155a7735fafe92487726c87668b9bfca78efc` | `gpu/config/gpu_driver_bug_list.json` |
| ANGLE | `0c9e4e1e8d83748c81066ceb09c4c7b4904ba28a` | `src/libANGLE/renderer/gl/renderergl_utils.cpp` |
| Godot 4 / Godot 3.x | `b251066` / `5e52fb7` | |
| LÖVE, SDL, miniquad | `ef388d4`, `d6fbbbe`, `39c928f` | |
| Dolphin, PPSSPP | `df4bd44`, `b00f806` | |

Local clones: `.references/mesa-adreno-pvr` (sparse), `.references/{godot,love,SDL,miniquad,RetroArch}`.

> **Later measurements.** Text below that says our bench did not vary buffer size
> was written before [`geometry-upload-measurements.md`](./geometry-upload-measurements.md).
> On Adreno 308 the cost does follow capacity, about 1.25 ms per MB, and it lands in
> the first draw after the update. Replacing a store at its exact size avoids it, while
> `glBufferData(NULL)` at capacity costs more as the capacity grows.

## Use this when

Use this before choosing how to update vertex and index buffers, how to clear
and switch render targets, or how to order and shape sprites on Android or iOS.
The conclusions that matter most:

1. **Updating a buffer the GPU may still be reading is the expensive case on all
   these GPUs.** Vendors describe two outcomes, a stall or a hidden copy, and
   say which one you get varies by GPU and driver.
2. **Update before you draw, once per frame.** Every vendor says this. Qualcomm
   says interleaving updates and draws "might cause the driver to maintain
   multiple copies of an entire VBO".
3. **A whole-buffer cost is real in at least one driver.** Mesa freedreno copies
   the rest of the buffer on the CPU in one specific path. Qualcomm's wording
   points the same way for its own driver. Nobody publishes the conditions, and
   our Adreno 308 numbers do not yet separate a copy from a wait. See
   [Explaining the Adreno 308 numbers](#explaining-the-adreno-308-numbers).
4. **A frame with no upload is the only cheap frame we have measured.** Skipping
   the update when nothing changed beats every alternative path.
5. **Adreno advertises no buffer mapping extension for GLES2.** The Adreno 308
   database report lists neither `GL_OES_mapbuffer` nor
   `GL_EXT_map_buffer_range`.
6. **HSR does nothing for blended sprites.** PowerVR and Apple remove hidden
   opaque fragments. A blended sprite is shaded in full. Qualcomm documents no
   HSR for Adreno, only early-Z and LRZ, and blending interferes with those too.

## Generation table

Limits are from one recent [gpuinfo][gpuinfo] report per GPU (**measured**;
report id in the last column). They vary by driver, so query them at runtime.
GMEM is the on-chip tile memory, from the kernel catalogs (**source-verified**).

| Family | Example GPUs | GLES level seen | Uniforms VS/FS, varyings, FS tex units, max tex | Key constraints | Report |
|---|---|---|---|---|---|
| Adreno 2xx | 200, 203, 205, 220, 225 | 2.0 | 251/221, 8, 16, 4096 | GMEM 128 to 512 KiB. Shader log length bug (Godot). 106 of 117 reports are Android 4.x, below our API 22 floor. | 3535, 1853 |
| Adreno 3xx | 304, 305, 306, 308, 320, 330 | 3.0, some 305/320/330 reports 2.0 | 256/224, 16, 16, 4096 | GMEM 96 KiB (304), 128 KiB (305B, 306, 306A, 307, 308), 256 KiB (305), 512 KiB (320), 1 MiB (330). Long list of workarounds in other renderers. | 7861, 8121, 8096 |
| Adreno 4xx | 405, 418, 420, 430 | 3.0 to 3.2 by driver | 256/224, 32, 16, 16384 | GMEM 256 KiB (405), 1.5 MiB (420, 430). | 7045 |
| Adreno 5xx | 505, 506, 508, 510, 530 | 3.1, 3.2 | 256/256, 31, 16, 16384 | GMEM 136 KiB (505 to 508), 272 KiB (509, 512), 1 MiB (530, 540). FP16 in Mesa from here. | 8217 |
| Adreno 6xx | 610, 612, 618, 650 | 3.2 | 256/256, 31, 16, 16384 | GMEM 132 KiB (610), 512 KiB (615, 618, 619), 1 MiB or more on most higher parts. | 8270 |
| Adreno 7xx | 702, 710, 730, 740, 750 | 3.2 (702: 3.1) | not sampled | Concurrent binning (documented for A7x). 702 is 128 KiB GMEM. | |
| PowerVR SGX (Series5) | 530, 540, 544, Apple 535/543/554 | 2.0 | 128/64, 8, 8, 2048 to 4096 | `lowp` is 10-bit fixed point. No ranged map on Android (only `OES_mapbuffer`). No `EXT_texture_rg` in the report. Reports are mostly Android 4 and 5, so few of these meet API 22. | 7880 |
| PowerVR Rogue | G6200, GX6250 (6XT), GE8100, GE8300 (8XE), GE8320, GE8322, GM9446 | 3.1, 3.2 | GE8100: 256/256, 15, 16, 4096. GE8320: 1024/1024, 15, 16, 8192 | `lowp` equals `mediump` (FP16). Context-lost recovery often fails on GE8 (Chromium). | 4044, 8073, 8272 |
| PowerVR Volcanic and later | AXE-1-16, BXE, BXM-4-64, BXM-8-256, BXS, D-Series | 3.2 | BXM-8-256: 1024/1024, 15, 24, 16384 | Same `lowp` as Rogue. Mesa has Vulkan only. | 8276 |
| Apple, PowerVR-licensed | A4 to A6X (SGX), A7 to A10 (G6430, GX6450, GT7600) | SGX: 2.0. A7 up: 3.0 | SGX 535/543: 128/64, 8, 8, 2048/4096 | All TBDR per Apple. OpenGL ES deprecated since iOS 12. | [Apple][apple-hw] |
| Apple-designed | A11 onward | 3.0 listed for A11 | not sampled | TBDR. Metal is the supported path. | |

Sources for the table: [`a2xx_catalog.c`, `a3xx_catalog.c` and siblings][linux-catalog]
for GMEM (chip `0x03000620` has `revn = 308`, `.gmem = SZ_128K`; Mesa calls the
same chip id `FD306A` in `src/freedreno/common/freedreno_devices.py:36`); KGSL
`adreno-gpulist.h:53` for the A304's 96 KiB; [Mesa `powervr.rst`][mesa-pvr] for
series names; [Wikipedia][wiki-apple] for the Apple chip list. A7 and ES3 come
from [Apple's GPU table][apple-gpus]. iOS 12 deprecation comes from the notice
on Apple's [archived guides][apple-design].

A database note on ES levels: 12 of the 174 Adreno 305 reports and 9 of the 105
Adreno 320 reports show ES 2.0 only, so an old driver can hold a 3xx back to
GLES2 (**measured**). Do not assume ES3 from the model number.

## Adreno

### Rendering model

Adreno divides a frame into bins, runs a **binning pass** that writes a
visibility stream to system memory using a position-only vertex shader, then
renders each bin in GMEM and resolves it to system memory (**documented**,
[Qualcomm overview][qc-overview]). **FlexRender** switches between that and
direct rendering per render target. "The driver heuristics ... are not exposed
to the developer", but a high ratio of vertex-shader texture samples to
vertices, a small number of vertices or draws, and tessellation or geometry
shaders generally trigger direct mode (**documented**, [mobile guide][qc-mobile]).
Qualcomm's current guide does not break any of this out for 3xx or older
hardware, and I could not read the older Adreno OpenGL ES guide (80-NU141-1), so
the generation of each behaviour is not documented here.

Mesa's equivalent decision, which is **not** the Android driver's:

- `fd/freedreno_autotune.c:138`: with no history, a batch goes to sysmem unless
  it cleared, has a `gmem_reason`, has more than 5 draws, or is multisampled
  (**source-verified**).
- `fd/a3xx/fd3_gmem.c:124`: hardware binning runs on a3xx only with no scissor
  optimization, at most 32 visibility pipes, and more than 2 bins
  (**source-verified**).

`GL_QCOM_binning_control` gives a hint with `CPU_OPTIMIZED_QCOM`,
`GPU_OPTIMIZED_QCOM` and `RENDER_DIRECT_TO_FRAMEBUFFER_QCOM`, set "right before
changing rendertargets or right after a swap or there will be a large
performance penalty" (**documented**, [Khronos][qcom-binning]). The reports for
2xx, 3xx and 405 list it; the 506 and 610 reports do not (**measured**). Nobody
I found publishes numbers for it.

**Bin count.** At 1280x720 with RGBA8 color only, 3.69 MB over 128 KiB of GMEM
needs at least 29 bins (**inferred**, ignoring alignment and depth). A depth
buffer doubles that. On a3xx each draw's commands run in each bin that replays
it. Mesa's docs say the command processor "is not a fast processor" and that
a5xx added draw states so that invisible draws skip state updates
(`docs/drivers/freedreno.rst:161`, **source-verified**). So a small-GMEM 3xx
plausibly pays more GPU time per draw than a 5xx (**inferred**, no published
numbers).

**How much is in flight.** The proprietary driver does not say. The KGSL kernel
driver allows 50 queued draw objects per context and 15 in-flight submissions
per queue (4 when more than one context is active)
(`adreno_dispatch.c:45,66,72,173`, **source-verified**). Qualcomm recommends `minImageCount=3` for Vulkan FIFO, and describes letting the CPU run ahead to frame N+2 while the GPU has not
finished frame N (**documented**, [mobile guide][qc-mobile]). Assume two to three
frames can reference a buffer (**inferred**).

**Concurrent binning** came with A7x and activates by itself unless dependencies
block it. Clears of a reused Z buffer block it (**documented**,
[overview][qc-overview], [mobile guide][qc-mobile]).

### Shader core and precision

- Unified, multithreaded, scalar: "The smallest component they support natively
  is a scalar component" (**documented**, [overview][qc-overview]). Packing into
  vec4 buys nothing on the ALU side, though Qualcomm does advise packing
  interpolators to save registers (**documented**, [mobile guide][qc-mobile]).
- `mediump` can be "twice as power-efficient and deliver twice the performance"
  in fragment shaders (**documented**, no generation stated). Mesa emits 16-bit
  ALU only for `gen >= 5` (`src/freedreno/ir3/ir3_compiler.c:442`,
  **source-verified**). Our own measurement found `mediump` behaving as fp16 on
  Adreno 308, with a computed coordinate sampling wrong texels in textures wider
  than about 2048 ([indexed sprite measurements](./indexed-sprite-measurements.md),
  **measured**). So the 3xx proprietary compiler honours `mediump` even though
  Mesa's does not use fp16 there.
- Half-precision vertex attributes are available through `GL_OES_vertex_half_float`
  (**documented**; listed on the 308 report).

GLSL ES 1.00 and driver quirks worth knowing, all **reported** unless marked:

| Applies to | Quirk | Source |
|---|---|---|
| 3xx | `gl_FragCoord` values sometimes flipped; old compilers crash reading `.zw` | Skia `GrGLCaps.cpp:4477` |
| 3xx, other 4xx | Must write `gl_FragColor`/output | Skia `GrGLCaps.cpp:4514` |
| 3xx, 42x | Initialize fragment outputs | ANGLE `renderergl_utils.cpp:2565` |
| 3xx | Lines dropped unless cull-face toggled | Skia `GrGLCaps.cpp:4264` |
| 3xx | `glDrawArrays` errors on a buffer that was mapped; Skia disables mapping for driver version > 127 | Skia `GrGLCaps.cpp:4101` |
| 3xx | Program binaries have wrong attribute locations; do not cache | Chromium 126 |
| 3xx | Large instanced draws crash | Chromium 221 |
| 3xx | GPUParticles unsupported "due to driver bugs"; poor packing builtins | Godot `config.cpp:228`, `particles_storage.cpp:124`, `stdlib_inc.glsl:2` |
| 220 and up | Shader info log length unreliable, Godot uses a 4096 buffer | Godot `shader_gles3.cpp:351` |
| below 6xx | Reports full integer precision, does not have it | PPSSPP `GLFeatures.cpp:523` |
| All | Negated booleans broken | Dolphin `DriverDetails.cpp:60` |
| All | `DrawArrays` with base vertex broken | Skia `GrGLCaps.cpp:4353` |
| All | Loops initializing variables crash | Chromium 246 |
| 4xx | Draws dropped after FBO invalidation; discard disabled | Chromium 103 |
| 4xx, 5xx | `glProgramBinary` crashes | Chromium 218 |
| 5xx, 6xx | Comparing a pair of matrices gives wrong results | Skia `GrGLCaps.cpp:4465` |
| 405, 530 | Flat interpolation slow (tested per the comment, no numbers) | Skia `GrGLCaps.cpp:1046` |
| 3xx | Skia performs color clears as draws (outside iOS) | Skia `GrGLCaps.cpp:4187` |
| Qualcomm | Mapped buffers crash after task switching on Android; PPSSPP keeps its mapping strategy disabled | PPSSPP `GLRenderManager.cpp:84` |

The list above is what other renderers hit. Treat each as a reason to test, not
as proof the engine has that bug.

### Memory and mapping

Adreno is unified memory, "using mostly write combined memory but with the
ability to map some buffers as cache coherent with the CPU" (Mesa
`docs/drivers/freedreno.rst:24`, **source-verified**). Reads from a mapped
buffer are therefore slow; Mesa logs `wc readback` as a performance warning
(`fd/freedreno_resource.c:867`). Writes should be sequential (**inferred**).
Freedreno buffer objects are tracked as a whole for GPU use; the only sub-range
tracking is `valid_buffer_range`, which records what has ever been written
(`fd/freedreno_resource.c:753,963`, **source-verified**).

KGSL allocates page by page from a pool (`kgsl_sharedmem.c:881`,
**source-verified**), so any new buffer object costs in proportion to its size
when no recycled object is available (**inferred**; I did not confirm that the
proprietary user-space driver allocates through this path per update).

### API level and what can be relied on

Extension lists below are from one [gpuinfo][gpuinfo] report each (**measured**).
Those reports are often taken on an ES3 context, so the list on a GLES2 context
could differ; I could not verify this.

| Feature | 2xx | 3xx (304, 306, 308) | 405 | 506, 610 |
|---|---|---|---|---|
| `OES_vertex_array_object` | yes | yes | yes | yes |
| `OES_element_index_uint` | yes | yes | yes | yes |
| `EXT_discard_framebuffer` | no | yes | yes | yes |
| `OES_mapbuffer`, `EXT_map_buffer_range` | no | **no** | no | no (ES3 core) |
| `EXT_buffer_storage` | no | no | no | yes |
| `OES_EGL_sync` (308 also lists `NV_fence`) | no | yes | yes | yes |
| `QCOM_tiled_rendering`, `QCOM_binning_control` | yes | yes | yes | tiled only |
| `EXT_texture_rg` in the list | no | no | no | no (ES3 core) |
| `OES_texture_npot` | yes | yes | yes | yes |

Practical result: on a GLES2 context on Adreno, `glBufferSubData`, `glBufferData`
and client-side arrays are the upload paths you can count on. Reaching
`glMapBufferRange` means requesting an ES3 context, and then Skia's and PPSSPP's
experience argues against it on 3xx.

### Costs a batched 2D renderer pays

- **Overdraw.** Qualcomm documents no HSR. Early-Z and LRZ can reject occluded
  pixels "at up to 4x the drawn pixel fill rate", which requires a depth buffer
  (**inferred**). Blending, stencil use,
  `discard`, masked writes and framebuffer reads can disable LRZ or early-Z
  (**documented**, [mobile guide][qc-mobile]). A blended sprite pass pays for every
  layer.
- **`discard`.** "If some pixels in a thread are killed and others are not, the
  shader still executes", and discard often disables hardware optimizations. Run
  such shaders after opaque draws (**documented**). Qualcomm also prefers alpha
  blending to `discard` when combining pass results (**documented**).
- **Draw calls and state.** "Minimize" render passes and group by pipeline, no
  per-call numbers (**documented**). "Ideally every triangle rasterized shades at least 4 pixels", and
  a triangle spanning several tiles is rasterized in full per tile, so "many
  triangles much larger than the bin size" can be inefficient (**documented**).
  Full-screen sprites are few, so this should matter little in 2D (**inferred**).
- **`glVertexAttribPointer`.** No published cost. Interleave attributes in one
  buffer with position first; Qualcomm warns against referencing many unique
  vertex buffers per shader (**documented**).
- **Indices.** Prefer the smallest type (**documented**). "All the Adreno GPUs
  have less than optimal performance when drawing w/ large index buffers" (Skia
  `GrGLCaps.cpp:4250`, **reported**, no numbers and no size threshold).
- **`glClear` and invalidate.** `glClear` minimizes GMEM loads and stores;
  `glInvalidateFramebuffer` and `EXT_discard_framebuffer` avoid them
  (**documented**). In Mesa, any buffer not cleared at the first draw is restored
  from system memory per tile (`fd/freedreno_draw.c:193`, **source-verified**).
- **Framebuffer switches.** Minimize passes (**documented**). Skipping a resolve
  needs an invalidate. In Mesa, an in-frame switch does not necessarily flush,
  because it keeps a batch per target and reorders, but the Android driver's
  behaviour is unpublished.
- **Texture upload.** Mid-frame upload to a texture in use is costly, from both
  our own numbers (one shared palette rewritten between draws took 6.3 ms against
  5.0 ms with separate textures on Adreno 308, **measured**,
  [indexed measurements](./indexed-sprite-measurements.md)) and Mesa, where tiled
  textures always go through a staging blit
  (`fd/freedreno_resource.c:864`, **source-verified**). Bulk upload ran about 2 to
  4 ms per MiB across our three test GPUs (**measured**, same document).
- **Readback.** Slow and synchronizing. Mesa's readback paths warn; Qualcomm says
  avoid `glClientWaitSync` and `glFenceSync` since `glSwapBuffers` already
  synchronizes (**documented**).
- **First draw from idle.** Chromium keeps `wake_up_gpu_before_drawing` for
  Qualcomm: "The first draw operation from an idle state is slow" (entry 49,
  **reported**).
- **Queue limits.** Unpublished for the proprietary driver. Mesa flushes a batch
  at 100,000 draws, when draw or primitive streams pass 8 MiB of bits, or when the
  ring is full (`fd/freedreno_batch.c:613`, **source-verified**). Not a practical
  limit for 2D.

### Buffer update behaviour

#### What Qualcomm says

> If you must modify Vertex Buffer Object contents on-the-fly when rendering a
> frame, batch as many of the VBO updates as possible before issuing any draw
> calls that use the modified VBO region. If using multiple VBOs, batch the
> updates for all the VBOs first, and then issue all the draw calls.
>
> Not doing so might cause the driver to maintain multiple copies of an entire
> VBO, which reduces performance.

(**documented**, [mobile guide][qc-mobile], "Batching vertex buffer object
updates".) That is the only statement on buffer updates I could find from
Qualcomm. It does not mention `glBufferSubData`, `glBufferData`, orphaning,
usage hints, frames from before the current one, or any generation. Two details
are worth noting: it says "entire VBO", and it says "modified VBO region", which
hints that the driver may track ranges. The same guide lists client-side vertex
arrays as a feature to avoid and says to prefer VBOs (**documented**).

#### What Mesa freedreno does

This is a different driver from the one on Android phones, on the same hardware.
I read it because it is the one public implementation; it shows a design that
Rob Clark's driver chose, not what Qualcomm's does.

`glBufferSubData` reaches `u_default_buffer_subdata`, which sets
`PIPE_MAP_DISCARD_WHOLE_RESOURCE` if the call covers the whole buffer and
`PIPE_MAP_DISCARD_RANGE` otherwise (`src/gallium/auxiliary/util/u_transfer.c:7`,
**source-verified**). From there (`fd/freedreno_resource.c:839` onward):

| Situation | What happens | CPU cost scales with |
|---|---|---|
| Range never written | Mapped unsynchronized (`:963`) | Bytes updated |
| Buffer idle | Direct write to a write-combined map | Bytes updated |
| Whole-buffer update, buffer busy | `invalidate_resource` swaps in a new BO of the same size and rebinds (`:737`) | Bytes updated, plus allocation unless recycled |
| **Partial update, buffer referenced by the unflushed batch** | `fd_try_shadow_resource`: new full-size BO, swap, **CPU copy of everything outside the updated range** (`:348`, `:386`, `:504`) | **Total buffer size minus bytes updated** |
| Partial update, buffer only referenced by already submitted work | Staging buffer for the range, blitted by the GPU (`:918`): "we don't need to shadow the whole resource" | Bytes updated |
| Partial update, staging not possible, or `reorder` off | Flush and wait for the GPU | GPU time remaining |

The source comment for the copy: "do shadowing back-blits on the cpu for buffers
-- requires about a page of DMA to make GPU copies worth it according to robclark"
(`:386`). After the shadow, the new BO is unreferenced, so further updates are
cheap until the next draw uses it. That gives exactly the pattern Qualcomm warns
about: update, draw, update, draw costs one whole-buffer copy per alternation,
while update, update, draw costs one or none (**inferred** from the code).

`glBufferData`:

- Same size, same usage, with data: `buffer_subdata` with
  `PIPE_MAP_DISCARD_WHOLE_RESOURCE` (`src/mesa/main/bufferobj.c:317`,
  **source-verified**).
- Same size, same usage, NULL data: `invalidate_resource`, which allocates a new
  BO **only if the old one is busy** (`:333`, `fd/freedreno_resource.c:737`,
  **source-verified**). Orphaning an idle buffer is free in Mesa.
- Different size or usage: release and create, including all validation.
- Usage hints: mapped to `PIPE_USAGE_*`. The shadow and staging logic above does
  not read them.

On a6xx only, Mesa also uses the threaded context, with its own buffer
replacement path (`fd/a6xx/fd6_context.cc:328`, `fd/freedreno_context.c:753`,
**source-verified**).

#### What engines and other projects report

- **bgfx [#706][bgfx-706]** (**measured**): a transient buffer update on Adreno 320
  (and two Mali-400 devices) took "15-30 ms with almost zero update size".
  Orphaning brought it to 0.1 ms. 3 of 9 tested devices showed the problem.
- **bgfx [#897][bgfx-897]** (**measured**): on Adreno 305 and 306, buffer updates
  cost 5 to 11 ms with `glBufferData`, `glBufferSubData` or orphaning, and a single
  draw took 30+ ms. Drawing from client memory took half the time. On Adreno 510,
  client memory was 17 FPS against 50 FPS with VBOs. So the answer flips between
  generations.
- **Dolphin** (**reported**, `DriverDetails.h:111`): "Both Adreno and Mali have
  issues when you call glBufferSubData or glMapBufferRange. The driver stalls in
  each instance no matter what you do." Its claim that they share code is
  unsupported and I would ignore it.
- **GLideN64 / mupen64plus-ae [PR 475][gliden]** (**reported**): "Adreno drivers for
  GLES3 GPU have issues with glBufferSubData", showing flickering, fixed by using
  `glBufferData` only. A correctness issue, no model or driver version given.
- **Skia** (**reported** with an unpublished measurement, `GrGLCaps.cpp:507`):
  tilers "have trouble with frequently changing VBOs. We've measured a performance
  increase using non-VBO vertex data for dynamic content", and it prefers
  client-side dynamic buffers on ARM, Imagination and Qualcomm when allowed.
- **PPSSPP** (**reported**, `GLRenderManager.cpp:76,93`): uses `glBufferSubData` on
  every mobile GPU. Mapping on Qualcomm is commented out for task-switch crashes.
- **LÖVE** (`StreamBuffer.cpp:511,550`, `OpenGL.cpp:168`): on a GLES context
  `isCoreProfile()` is false, so streaming geometry stays in **client memory**. The
  orphan path (`:90`) and the comment that mapping stalls drivers with a command
  thread apply to desktop core profiles only. **SDL** (`SDL_render_gles2.c:193,1425`): cycles 8
  VBOs. **Godot 4** (`rasterizer_canvas_gles3.cpp:568,2786`): cycles 3 sets with
  fences. **Godot 3** (`rasterizer_storage_gles2.h:1419`, `.cpp:6712`): orphans by
  default. **miniquad** (`src/graphics/gl.rs:1407`): plain `glBufferSubData`. No
  consensus, but SDL, Godot and LÖVE all avoid writing in place to a buffer the GPU
  may be reading.

### Explaining the Adreno 308 numbers

Our bench: Android 8.1, GLES2 context, median CPU time per frame on the render
thread, about 60 fps vsync.

| Frame | Median CPU | Over no-upload |
|---|---|---|
| No upload | 2.1 ms | |
| 256 B of a 1 MB-scale buffer | 3.6 ms | +1.5 ms |
| About 1 MB re-upload | 5.7 to 7.5 ms | +3.6 to +5.4 ms |
| 32 small calls | slightly below one larger covering call | |

**Bottom line: I cannot prove a single explanation.** The numbers fit a two-part
model, and the first part has several candidate causes.

**What the data supports (inferred from the measurements above):**

- Cost is roughly *flat charge + per-byte charge*. The flat part is about 1.5 ms.
  The per-byte part is about 2.1 to 3.9 ms per MB, if the flat charge also applies
  to the big upload (260 to 480 MB/s), or 3.6 to 5.4 ms per MB if it does not. The
  first figure matches the 2 to 4 ms per MiB we measured for texture uploads, so
  per-byte looks like an ordinary copy into driver-owned, likely write-combined
  memory.
- The flat part is not charged per call. If each small call paid 1.5 ms, 32 calls
  would add 48 ms. They add less than one larger call. So it is charged at most
  once per frame or per "version" of the buffer. This assumes the 32 calls are not
  separated by draws. With draws in between, Qualcomm's warning and Mesa's code both
  predict something much worse, so that result does not transfer.
- 32 small calls beating one covering call then follows from fewer bytes copied,
  with a small overhead per call.

**Candidate causes of the flat 1.5 ms:**

| | Candidate | Evidence | Fit |
|---|---|---|---|
| H1 | Driver copies the whole buffer (or most of it) on the first update to an in-flight buffer | Qualcomm: "multiple copies of an entire VBO" (**documented**, hedged). Mesa does this in one path (**source-verified**, different driver). | Fits the once-per-version behaviour. At the measured 260 to 480 MB/s, 1.5 ms copies only 0.4 to 0.7 MB, so a full 1 MB copy at upload speed is somewhat too slow. Fits if "1 MB-scale" is smaller, or the copy is faster than the upload path. |
| H2 | Implicit wait for earlier GPU work | Apple documents this for its GLES (**documented**, other vendor). Dolphin and bgfx #706 report Adreno stalls. bgfx saw 15 to 30 ms on Adreno 320; ours is much smaller. | Fits the once-per-frame behaviour if the frame's GPU work is light. Should vary with GPU load. |
| H3 | Allocating a fresh buffer object (kernel page work plus GPU mapping for about 256 pages) | KGSL allocates per page (**source-verified**). Whether the user-space driver takes this path per update is unknown. | A 256 B update must preserve the rest of the buffer, so a new allocation implies a copy as well. This would be part of H1, not an alternative to it, unless allocation dominates the copy. |
| H4 | Queued commands get flushed, or the GPU gets woken, by the first sync point | Chromium 49 on idle GPUs (**reported**). | Possible. No direct evidence. |

**Does a cost proportional to total buffer size exist on A308?** The bench cannot
say, because it never varied the buffer size. It is plausible, not shown.

**Experiments that would separate these** (none run; no heavy commands were allowed
during this research):

| Change | H1 copy | H2 wait | H3/H4 |
|---|---|---|---|
| Fix 256 B update, vary capacity 64 KiB to 4 MiB | Flat cost grows with capacity | Unchanged | H3 grows, H4 unchanged |
| Fix capacity, vary GPU load (pixels drawn) | Unchanged | Grows | Unchanged |
| Add `glFinish` before the update (diagnostic only) | Disappears | Moves into `glFinish` | H4 moves into `glFinish` |
| Round-robin N buffers, N from 2 to 5 | Disappears at some N | Disappears at the same N | Same |
| Time the `glBufferSubData` call itself, not only the frame | Spends in the call | Spends in the call | H4 may spend elsewhere |
| p50 against p95 of the flat cost | Narrow | Wide | |
| Watch KGSL's `page_alloc` sysfs stat over time (`kgsl_sharedmem.c:309`) | Churn or growth | Flat | H3 churn |

The first row answers the size question directly and needs only the existing bench.

## PowerVR

### Rendering model

TBDR: the tiler runs all vertex work and writes the **Parameter Buffer (PB)**, tile
lists plus transformed geometry, to system memory. Then each tile fetches its list.
The Image Synthesis Processor runs HSR and depth/stencil using fast on-chip memory,
the tag buffer records which triangle is on top per pixel, and only visible pixels
get shaded (**documented**, [per-tile rasterization][img-tile], [Beets][img-beets]).
There is no direct-mode fallback in the documents I read. All cores are managed by
firmware (**documented**, [further TBDR details][img-further]). The tiling front end
of Rogue "bears a strong resemblance" to later SGX (**documented**,
[Beets][img-beets-tiling]).

Tile size: 32x32 pixels in Imagination's docs (**documented**,
[MRT page][img-mrt]). Mesa's GE8300 device info sets `has_tile_size_16x16`
(`src/imagination/common/device_info/ge8300.h:41`, **source-verified**), so do not
hard-code a size.

**Frames in flight.** "Graphics processors tend to have at least one frame of
latency", and vertex work of one frame runs in parallel with fragment work of the
previous one (**documented**, [mid-frame buffers][img-midframe],
[synchronisation rule][img-sync]). Assume a buffer can be read for two frames or
more (**inferred**).

**Parameter buffer overflow.** When the PB overflows during vertex processing, the
GPU "will enter smart parameter mode (SPM) and attempt to grow the parameter
buffer", and "you may notice some hitching" (**documented**, Imagination staff on
the [forum][img-pb-forum]). SPM makes the driver "perform a partial render", which
forces a load and store of attachments, and is described as rare (**documented**,
[render passes][img-rp]). Rough PB estimate from staff: number of vertices times
size in bytes. No threshold or default size is published. Each varying takes PB
space (Rosenzweig, on Apple's hardware, [part 5][alyssa-5], **inferred** to apply
here). An SGX-era driver also postpones FBO renders until a draw references them,
and kicks when too many have queued: "Kicking render due to frag buffer space"
([forum reply][img-kick], **reported**).

### Shader core and precision

| Modifier | SGX | Rogue and Volcanic |
|---|---|---|
| `highp` | FP32 | FP32 |
| `mediump` | FP16 per the current doc; Apple describes it as parallel, unlike scalar `highp` | FP16 with a dedicated SOP pipeline on most cores, up to double throughput |
| `lowp` | **10-bit fixed point, range (-2, 2), precision 1/256** | FP16, same as `mediump` |

(**documented**, [Demystifying Precision][img-precision].) Consequences:

- Overflowing `lowp` on SGX is easy, including intermediate results.
- Read samplers as `lowp` unless half-float, float or depth (**documented**,
  [uploading textures][img-tex]).
- On SGX, `highp` runs on a scalar unit, `lowp` swizzles are expensive, and passing
  `lowp` into built-ins taking `mediump` adds conversions (**documented** by Apple
  for its SGX, [hardware guide][apple-hw]).
- Uniforms: 64 fragment vectors on SGX 535/543/544. A uniform-heavy shader that
  fits Adreno may not fit SGX (**measured**, report 7880, Apple's table).

Quirks, all **reported**:

| Applies to | Quirk | Source |
|---|---|---|
| SGX 5xx | Shader precision "bad and terrible"; PPSSPP changes its shaders | PPSSPP `GLFeatures.cpp:112` |
| Later PVR | "Bad" precision (unsure about Rogue per the comment) | PPSSPP `GLFeatures.cpp:122` |
| SGX 54x, GX6250, G6200 | Program fails if `gl_Position` is not set | Chromium 262 to 264 |
| SGX 54x | Mipmaps unreliable; `GL_RED` `glTexSubImage2D` much slower than `GL_ALPHA` | Skia `GrGLCaps.cpp:4122,4127` |
| SGX 54x, Rogue | Skia performs color clears as draws (outside iOS) | Skia `GrGLCaps.cpp:4187` |
| SGX 5 older | ETC1 NPOT crashes; framebuffer discard flickers | Chromium 91, 42 |
| SGX 540 | `GL_OUT_OF_MEMORY` on zero-size buffer | Chromium 98 |
| Imagination (Android) | `glClear` does not always work | Chromium 95 |
| Imagination | Context switching buggy; program binary collisions; max texture units limited to 13 in the Chromium workaround | Chromium 22, 496, 491 |
| GE8300 | Dithering performance cliff; must set a texture parameter on bind for mipmaps; `GL_UNPACK_ROW_LENGTH` unreliable | Skia `GrGLCaps.cpp:885,4288` |
| Imagination, Android up to Q | Setting texture levels may crash | Skia `GrGLCaps.cpp:4327` |
| GE8 | Context-lost recovery often fails | Chromium 299 |
| All | Transform feedback shader cache disabled | Godot `config.cpp:251` |
| All | Bitwise negation broken on older drivers | Dolphin `DriverDetails.cpp:106` |
| All | Same-texture copy needs `glFinish` if source has pending rendering | ANGLE `renderergl_utils.cpp:2823` |

### Memory and mapping

Unified memory. The PB and vertex data live in system memory (**documented**,
[Parameter Buffer][img-pb]). I found no vendor statement on cache coherence or
write-combining for buffers. The driver's internal texture layout is reformatted by
dedicated hardware "very fast" (**documented**, [uploading textures][img-tex]).

### API level and what can be relied on

| Feature | SGX 544MP (report 7880, ES 2.0) | Rogue (GE8100, GE8320, ES 3.2) | BXM-8-256 |
|---|---|---|---|
| `OES_vertex_array_object` | yes | yes | yes |
| `OES_element_index_uint` | yes | yes | yes |
| `EXT_discard_framebuffer` | yes, buggy on old drivers | yes | yes |
| `OES_mapbuffer` | yes | yes | yes |
| `EXT_map_buffer_range` | **no** | ES3 core | ES3 core |
| `EXT_buffer_storage` | no | yes | yes |
| `EXT_shader_framebuffer_fetch` | no | yes | yes |
| `EXT_texture_rg` | no | yes | yes |
| `OES_EGL_sync` | yes | yes | yes |

(**measured**, one report each.) `OES_mapbuffer` maps the whole buffer with no
unsynchronized flag, so on SGX on Android there is no way to write around the GPU
through mapping (**inferred**).

### Costs a batched 2D renderer pays

- **Overdraw with HSR.** On opaque geometry, HSR removes overdraw "regardless of draw
  call submission order": 4.7 fragments shaded per pixel down to 1.2 in a sample
  frame, the remainder being blended UI (**measured**, [HSR efficiency][img-hsr]).
  Sorting opaque by depth or doing a Z pre-pass is wasted (**documented**,
  [sorting][img-sort], [Z pre-pass][img-zpre]).
- **Alpha blending.** "Enabling alpha blending eliminates the benefits of deferred
  rendering" for those fragments (**documented**, [alpha blend rule][img-blend]). A
  2D sprite pass that blends everything gets nothing from HSR. Read-modify-write for
  blending runs in on-chip memory (**documented**, [further TBDR details][img-further]),
  so the cost is the extra shading, not the blend.
- **`discard`.** Avoid; prefer alpha blending. Alpha-tested primitives defer their
  depth writes, and "subsequent primitives cannot be processed until the depth
  buffers are updated" (**documented**, [discard rule][img-discard]). Submit opaque,
  then alpha-tested, then blended.
- **Sprite geometry.** "The discard keyword should be avoided in favour of alpha
  blending." A tight dodecagon around a circular sprite cuts wasted fragments from
  22% to 3%, and "any impact" of extra vertices "is most likely outweighed"
  (**documented**, [sprite rendering][img-sprite]). This is the only vendor guidance
  I found aimed at 2D sprites.
- **Draw calls.** Many light draws "can incur unnecessary overhead" (**documented**,
  [draw call size][img-drawsize]). Sort by state, not distance (**documented**).
- **`glVertexAttribPointer`.** "Always use VAOs when working with SGX, Rogue or
  Volcanic" (**documented**, [VAOs][img-vao]). Keep the same VBO layout for meshes
  using the same vertex shader. Padding vertices to 16 bytes "may" help on some
  devices (**documented**, [vertex buffers][img-vb]). No per-call number.
- **`glClear`.** One full clear at frame start takes the fast path, no pixels drawn.
  A partial clear (partial color mask) reads the previous frame in as a full-screen
  primitive and adds a second one, plus a tile accelerator flush from the state
  change (**documented**, [glClear][img-clear]). Not clearing loads the previous frame
  into tile memory (**documented**, [clear rule][img-clear-rule]).
- **Invalidate.** "Highly recommended" for depth and stencil on FBOs;
  `eglSwapBuffers` already discards the backbuffer's (**documented**). Chromium
  disables discard on old SGX 5 drivers (**reported**).
- **Framebuffer switches.** Render FBOs in series; switching away flushes partial
  renders to system memory (**documented**, [sorting][img-sort]).
- **Texture upload.** `glTexImage2D` defers real upload to first use. Upload at load
  time, avoid uploading to a texture already used this frame, and force the upload by
  drawing offscreen with the texture bound (**documented**, [uploading][img-tex]).
- **Readback and sync.** `glReadPixels`, `glFinish`, `glFlush`, `eglClientWaitSync`
  are all "synchronisation functions" to remove. Reading a framebuffer is "one of the
  most common causes of poor application performance" (**documented**,
  [synchronisation][img-sync-topic], [rule][img-sync]).
- **Threads.** Keep one primary rendering thread; `eglMakeCurrent` is costly
  (**documented**, same page).

### Buffer update behaviour

Imagination's most direct statement ([mid-frame rule][img-midframe], **documented**):

> Therefore, altering a resource required by an outstanding render will usually result
> in one of the following actions being taken: Stall in the buffer modifying API call
> until the outstanding render completes. A new temporary buffer allocated for the new
> data, so the buffer modifying API call can complete without stalling the CPU thread.
> ...
> The stalling and ghosting behaviour of graphics processors varies between different
> GPUs and driver versions. For optimal performance, only modify vertex buffers and
> textures when absolutely necessary. If buffers must be modified, use application-side
> circular buffering so that the graphics processor can read from one buffer object
> while the application's CPU thread writes to another. This prevents the stalling and
> ghosting behaviours.

And on VBOs ([VBO page][img-vbo], **documented**):

- "The graphics chip tends to process multiple frames at a time, so the driver has to
  internally allocate multiple buffers for dynamic VBOs so that each frame has a unique
  dynamic buffer associated with it."
- Split dynamic from static vertex data "so only the dynamic VBOs need to be resubmitted
  per frame, rather than the entire vertex data set."
- "A VBO that will never change should always set the STATIC_DRAW flag, while a VBO whose
  contents will change should never set it." This is the only usage-hint rule.
- A ring buffer in one VBO, mapped with `glMapBufferRange`, with fences so that data "is
  no longer being used by the graphics core". Requires ES3 or the extension.
- "Do not create a VBO for every mesh", and group meshes to minimize rebinding.

`glBufferData` with NULL is not mentioned on any page I read. A [forum question][img-fast]
asking exactly this ("ever changing triangle set") only got a pointer to a guide section.

Independent reports: Chromium entry 1, "Imagination driver doesn't like uploading lots of
buffer data constantly" (crbug 178093), which makes `GL_STREAM_DRAW` buffers into
client-side arrays on Android (**reported**; `buffer_manager.cc:360`). Skia's client-side
preference above applies too. Dolphin marks buffer streaming as broken on Imagination
(`DriverDetails.cpp:66`, **reported**). PPSSPP: on GX6xxx on iOS 10.3, "mapping has little
improvement, explicit flush is slower" (`GLRenderManager.cpp:76`, **reported**).

**Size-proportional cost?** The docs describe "temporary buffer" and "a unique dynamic
buffer", which suggest a per-buffer rather than per-range copy (**inferred**), but no source
says whether the copy covers the whole buffer or the range. Undetermined.

### Open driver source

None for GLES. Mesa's `src/imagination` is a Vulkan driver only, with active support for
AXE-1-16M, BXM-4-64 and BXS-4-64, partial GX6250, and device info without support for GE8300,
G6110, GE7800 and others (`docs/drivers/powervr.rst`, **source-verified**). Its partial-render
and free-list code shows the mechanism exists, not how the GLES driver handles buffers.

## Apple GPUs

### Rendering model and what the iOS host gets

"All GPUs used in iOS devices use tile-based deferred rendering", and hardware "does not begin
processing vertices and shading pixels until you present the renderbuffer or flush the command
buffer" (**documented**, [tuning guide][apple-perf]). A4 to A10 used licensed PowerVR GPUs; A11
was "for the first time an Apple-designed" GPU ([Wikipedia][wiki-apple]; lineage from other
sources, not an Apple statement). Rosenzweig calls AGX "rumoured to be derived" from PowerVR, and
finds PowerVR's parameter buffer terminology in its counters ([part 5][alyssa-5], **inferred** by
her). Mesa's Asahi docs agree ("descended from the PowerVR architecture",
`docs/drivers/asahi.rst:386`).

OpenGL ES has been deprecated since iOS 12, and Apple's guides for it are retired (**documented**,
[notice on the guides][apple-design]). The A7 was the first with ES 3.0, and A7 to A11 are listed
for Metal and ES 3.0 ([Apple table][apple-gpus]). The engine's iOS check uses deployment target 15.0;
from memory iOS 15 starts at A9, which would rule out SGX devices (unverified). I found nothing on
whether Apple's GLES on current hardware is layered over Metal.

Apple's docs for GLES pre-date Apple-designed GPUs. Assume they describe the behaviour they had on
PowerVR and that newer drivers were not re-documented (**inferred**).

### Buffer updates

- **`glBufferSubData` "incurs a performance penalty because it flushes the command buffer and waits
  for all commands to complete. Double or triple buffering can reduce this performance cost somewhat."**
  (**documented**, [vertex data][apple-vertex].) This is the strongest vendor statement on any family.
- "A draw command from the last frame rendered may still be utilizing the GPU while the CPU is attempting
  to access buffer memory ... causing the buffer update call to block" (**documented**, same page).
- Modifying an object in use: "may block until the object is no longer in use" or OpenGL ES "may implicitly
  duplicate the object" (**documented**, [application design][apple-design]). "Modifying an OpenGL ES object
  can be expensive when the modification is not performed at the start or the end of a frame."
- Recommended instead: `glMapBufferRange` with `GL_MAP_UNSYNCHRONIZED_BIT` and a fence, available as
  `EXT_map_buffer_range` and `APPLE_sync` even on SGX under ES2 (**documented**, [hardware guide][apple-hw]).
- "In iOS, `GL_DYNAMIC_DRAW` and `GL_STREAM_DRAW` are equivalent" (**documented**).
- VAOs: configure once, never change at runtime; with double buffering, keep a set of VAOs per buffer
  (**documented**).
- Metal: three dynamic buffers and a semaphore is "the ideal solution", "avoid creating new buffers per
  frame" (**documented**, [triple buffering][apple-triple]).

Measurements: bgfx [#897][bgfx-897], forced ES2, client memory against VBOs: same FPS on iPhone 5 (30), 5s
(55+) and 6s (57 to 60) test devices (**measured**, rough). So the Android result does not carry over.

**Size-proportional cost?** "Implicitly duplicate the object" suggests whole-object (**inferred**), but the
flush-and-wait statement describes a cost that scales with GPU work instead. Undetermined.

### Other costs

- HSR is disabled, for the affected fragments, by blending, alpha test, `discard` and `gl_FragDepth`
  (**documented**, [tuning guide][apple-perf]).
- Order: opaque, then `discard`, then blended. Apple adds alpha blending with alpha 0 as a replacement for
  `discard`, and notes the cost of extra vertices "is much less than that of running fragment shaders whose
  results will be unused" when trimming sprites (**documented**).
- Depth sorting of opaque geometry "effectively duplicates the work done by the GPU" (**documented**).
- `glClear` at the start of each frame avoids a load; invalidate depth, stencil and multisample at the end
  (**documented**). Avoid switching targets and returning; "the texture's contents must be repeatedly
  transferred" (**documented**).
- `glGet*`, including `glGetError`, may run previous commands (**documented**, [application design][apple-design]).
- "Periodic flushing" is unnecessary: TBDR "depends on buffering all vertex data in a scene at once"
  (**documented**).
- Keep renderbuffer dimensions a multiple of 32 pixels (**documented** for SGX, [hardware guide][apple-hw]).
- **Partial renders** on AGX: the "Tiled Vertex Buffer ... may cause a Partial Render if full. A Partial Render is
  when the GPU splits the render pass in order to flush the contents of that buffer." (WWDC, quoted in
  [part 5][alyssa-5], **documented**.) Rosenzweig adds that partial renders need "tremendous" memory bandwidth, and
  that the buffer starts small and grows (**inferred** from her tracing).
- Skia excludes iOS from its PowerVR clear-as-draw workaround, so iOS's PowerVR driver was not considered affected
  (`GrGLCaps.cpp:4187`, **reported**).
- WebGL1 on iOS and any other browser allows neither client-side arrays nor mapping, so there the only paths are
  `bufferData` and `bufferSubData` (Skia comment at `GrGLCaps.cpp:526`, **reported**, plus the WebGL1 API).

## Cost proportional to total buffer size: summary

| Family and driver | Evidence | Direction | Label |
|---|---|---|---|
| Adreno, Mesa freedreno | Partial update while referenced by the unflushed batch copies everything else | **Yes, in this one path.** No in the others. | source-verified |
| Adreno, proprietary | "multiple copies of an entire VBO" when updates and draws interleave | Yes, hedged ("might") | documented |
| Adreno 308, our bench | 1.5 ms flat for 256 B; buffer size not varied; arithmetic fits a partial copy, or no copy | **Not determined** | measured, then inferred |
| Adreno 320 (bgfx) | 15 to 30 ms at almost zero bytes, fixed by orphaning; size not reported | Consistent with a stall | measured |
| KGSL | Page-by-page allocation for any new buffer object | Yes, for allocation, if a new buffer is taken | source-verified |
| PowerVR, proprietary | "temporary buffer", "unique dynamic buffer" per frame | Suggestive, unspecified | documented, then inferred |
| Apple GLES | Flush and wait, or "duplicate the object" | Mostly not size-based; undetermined | documented |

No source says the opposite outright, either: I found no vendor or driver code stating that partial updates are always
range-sized on busy buffers. The GLES spec requires only that updates appear to take effect in order; the Khronos man
page says earlier rendering "must drain" and suggests multiple buffer objects ([glBufferSubData][khr-subdata]).

## Implications for a batched 2D renderer

### Alternatives compared

| Path | CPU cost | Keeps old contents | Available | Evidence for | Evidence against |
|---|---|---|---|---|---|
| In-place `glBufferSubData`, one buffer | Flat charge when in flight, plus bytes | Yes | Everywhere | Measured small on A308 | Apple: flushes and waits. A320: 15 to 30 ms |
| Skip the update | Near zero | Yes | Everywhere | A308: 2.1 ms against 3.6 ms | Only when nothing changed |
| Orphan (`glBufferData` NULL) then upload | Allocation plus all bytes in use | **No** | Everywhere | A320: to 0.1 ms. Godot 3 | A306: no clear gain in one report. Churn and possible out-of-memory ([Samsung][samsung]) |
| Round-robin N whole buffers | Bytes for this buffer; no sync if N exceeds in-flight frames | Per buffer; N retained copies diverge | Everywhere | Imagination, Apple, GLES man page, SDL (8), Godot 4 (3) | N times memory. Partial updates must replay across buffers |
| Ring in one buffer, `glBufferSubData` | Depends on range tracking | Yes | Everywhere | "modified VBO region" hint (Qualcomm) | Mesa tracks busy per buffer; once wrapped, it behaves like in-place |
| Ring in one buffer, mapped unsynchronized, fences | Bytes | Yes | ES3 or extension; **not on Adreno GLES2 or SGX Android; not WebGL1** | Imagination, Apple | Skia and PPSSPP distrust mapping on 3xx. Qualcomm says avoid fences |
| Many small buffers | Rebind and attrib pointer setup per switch | Yes | Everywhere | If the cost is size-based, small buffers cap it (**inferred**) | Imagination: no VBO per mesh. Qualcomm: few unique VBOs per shader. "One large ring" is Imagination's style |
| Client-side arrays | Copy per draw | n/a | GLES2 only; **not WebGL1, not ES3 VAOs** | Skia, Chromium, LÖVE on GLES. A305/306: half the time of VBO | Qualcomm lists it to avoid. A510: 17 against 50 FPS |

Sources disagree on the last row and on fences. Qualcomm says avoid `glFenceSync` and `glClientWaitSync`; Imagination and
Apple recommend fences for ring buffers. These recommendations may be tuned to different hardware. Without numbers, I would
not pick either side from the docs alone.

### Do

- **Do skip uploads when nothing changed, and keep changing geometry out of buffers that do not change.** *All families.*
  Evidence: A308 2.1 ms with no upload (**measured**). Imagination, Apple and Samsung all recommend splitting by update rate
  (**documented**).
- **Do upload all ranges before the first draw that uses the buffer; never alternate update and draw.** *All families.*
  Evidence: Qualcomm's text (**documented**), Apple "start or the end of a frame" (**documented**), Imagination's mid-frame
  rule (**documented**), Mesa's shadow path (**source-verified**).
- **Do issue several small `glBufferSubData` calls rather than one covering call, when the ranges are sparse and no draw
  separates them.** *Measured on Adreno 308 only.* Evidence: our bench (**measured**). Do not extrapolate the result to draws
  between calls or to PowerVR.
- **Do make buffer strategy switchable per GPU and decide from measurements on real devices.** *All.* Evidence: the Imagination
  statement that behaviour "varies between different GPUs and driver versions" (**documented**), and bgfx's A306 and A510 flip
  (**measured**). Run the size-varying experiment above first.
- **Do consider round-robin with N at least 3 for fully regenerated per-frame geometry.** *All; first choice on PowerVR and Apple
  by vendor advice.* Evidence: Imagination, Apple (**documented**), SDL, Godot 4 (**source-verified** engine code). If only ranges
  change between frames, each buffer needs its own pending ranges, because each lags the others (**inferred**).
- **Do orphan only when re-uploading all geometry that frame uses.** *All.* Evidence: Orphaning discards contents by definition;
  A320 improvement (**measured**). One report shows no clear gain on 305 and 306 (**measured**).
- **Do use a full `glClear` at the start of each target's rendering, and discard depth and stencil at the end when
  `EXT_discard_framebuffer` is available and not blocked.** *All tilers.* Evidence: Qualcomm, Imagination, Apple (**documented**).
  Block list: old SGX 5, Adreno 4xx (Chromium, **reported**).
- **Do finish one render target before starting another.** *All tilers.* Evidence: Imagination, Apple, Samsung (**documented**).
- **Do use VAOs when `OES_vertex_array_object` is present.** *PowerVR and Apple firmly; present on every Adreno report too.*
  Evidence: Imagination "Always use VAOs" (**documented**), Apple (**documented**). Not guaranteed on WebGL1 (extension).
- **Do keep one interleaved layout, position first, 16-bit indices.** *All.* Evidence: Qualcomm, Imagination (**documented**). Keep
  index ranges small on Adreno (Skia, **reported**).
- **Do use blending, not `discard`, for sprite transparency, and draw opaque first when there is an opaque set.** *All.* Evidence:
  Imagination, Qualcomm, Apple (**documented**). Note that all three agree; this is rare.
- **Do tighten sprite geometry for large, mostly transparent sprites.** *PowerVR and Apple, by their docs. On Adreno unmeasured; it
  wants triangles of at least 4 pixels.* Evidence: 22% to 3% for a circle (**documented**).
- **Do use `mediump` for colors and small-range math, and read textures straight from varyings.** *All.* Evidence: Qualcomm doubling
  claim (**documented**); wrong texels above about 2048 on Adreno 308 at `mediump` (**measured**, our data). On SGX, keep `lowp` values
  within (-2, 2) (**documented**).
- **Do upload textures at load time, and warm them up on PowerVR by drawing them offscreen.** *PowerVR documented; all families
  benefit.* Evidence: Imagination (**documented**); our 19 to 95 ms first-show costs (**measured**).
- **Do keep palette rows and atlases out of in-use rewrites: write them before the first draw that frame.** *All.* Evidence: our shared
  palette measurement (**measured**), Imagination (**documented**).
- **Do keep the `GL_STREAM_DRAW` hint on per-frame buffers in the web host.** *WebGL on Imagination under Chromium for Android.* Evidence: Chromium turns `GL_STREAM_DRAW` buffers
  into client-side arrays there (`buffer_manager.cc:360`, entry 1; Skia `GrGLBuffer.cpp:60`, **reported**). What it does elsewhere is unverified.
- **Do keep a small GPU workaround table keyed on `GL_RENDERER` and driver version, and add entries only when reproduced.** *All.*
  Evidence: the tables in this document (**reported**).

### Avoid

- **Avoid assuming a small `glBufferSubData` costs only what its bytes cost.** *All.* Evidence: A308 1.5 ms for 256 B (**measured**),
  A320 15 to 30 ms at almost no bytes (**measured**), Apple (**documented**).
- **Avoid `GL_STATIC_DRAW` on buffers that change.** *PowerVR documented; others unverified.* Evidence: Imagination (**documented**).
  Expect no difference between `STREAM` and `DYNAMIC` on iOS (**documented**).
- **Avoid building on `glMapBufferRange` for Android GLES2.** *Adreno 3xx, SGX.* Evidence: not advertised on those reports (**measured**),
  Skia and PPSSPP disabling it on Adreno (**reported**).
- **Avoid per-frame `glFinish`, `glReadPixels`, `glGet*` and `glCheckFramebufferStatus` in release builds.** *All.* Evidence: Imagination,
  Apple (**documented**).
- **Avoid partial color-mask clears at frame start.** *PowerVR documented; on any tiler they risk a load (**inferred**).*
- **Avoid uploading to a texture already used in this frame.** *All.* Evidence: Imagination (**documented**), Apple (**documented**).
- **Avoid depth buffers purely for 2D ordering unless measured.** *Adreno especially.* A depth attachment takes GMEM, increasing bins
  (**inferred**). Whether HSR on PowerVR saves anything for opaque sprites with depth testing off is unverified; Apple says HSR uses the
  depth buffer (**documented**).
- **Avoid unbounded per-frame geometry on PowerVR and Apple without watching for partial renders.** PB overflow causes a load, store and
  hitching (**documented**). Use PVRTune or Metal counters; no numeric budget exists.
- **Avoid `flat` varyings on Adreno** if ES3 paths are ever added. Evidence: Skia (**reported**).
- **Avoid a program binary cache on Adreno 3xx.** Evidence: Chromium 126 (**reported**).

## Open questions

Could not verify, and worth saying plainly:

1. **Why A308 pays 1.5 ms for a 256 B update.** No Qualcomm statement or public source covers its proprietary driver. See the experiments.
2. **Whether cost grows with total buffer size on any proprietary driver.** Qualcomm's "entire VBO" is the closest statement. No published
   measurement varies size while holding update size fixed.
3. **What Adreno's proprietary driver does for `glBufferSubData` when the buffer is busy from an earlier frame, and for `glBufferData(NULL)`.**
   Not documented. The Android driver is closed.
4. **Adreno 80-NU141-1 developer guide.** I could not read it; mirrors returned 403, 410 or failed DNS, and the Scribd copy had no body text.
   Search snippets confirm it exists and covers FlexRender and buffer subrange mapping. The current Game Developer Guide (80-78185-2) is what
   this document uses. It may have dropped older-generation detail. Older PowerVR "Performance Recommendations" PDFs were not read either; the
   web archive refused requests.
5. **Direct/binned thresholds.** Unpublished ("not exposed"). The generation in which FlexRender began is also unverified.
6. **Frames in flight** for proprietary Adreno and PowerVR drivers. Only general statements and KGSL's queue limits.
7. **PowerVR PB default sizes and overflow thresholds.** None published. Whether SGX has the same growth behaviour as Rogue is unverified.
8. **Ghost copy granularity** on PowerVR and Apple: whole object or range. Not stated.
9. **HSR with depth testing off.** No document says whether a later opaque sprite in painter's order causes an earlier one to be skipped without a
   depth attachment.
10. **`glVertexAttribPointer` cost.** No family publishes a number. Every claim is qualitative.
11. **Extension lists on an actual GLES2 context.** The gpuinfo reports can come from an ES3 context. Check on the device by creating a GLES2 context
    and reading `GL_EXTENSIONS`.
12. **Apple's GLES on Apple-designed GPUs**: layered over Metal or not, and whether the retired guide's `glBufferSubData` statement still holds.
13. **Memory coherence on PowerVR and Apple buffers.** Apple's Metal resource-options page was not read.
14. **Godot's Adreno 3xx particle notes** are about a specific driver range; Godot left its driver-version bypass commented out, so the fix status is
    unknown (`config.cpp:243`).

## Sources

Vendor documents:

- **qc-mobile**: Qualcomm, [Adreno GPU on Mobile: Best Practices][qc-mobile], Game Developer Guide 80-78185-2. Read in full for buffers, tiling, Z, discard,
  precision. Public Markdown at the linked URL (the HTML page renders only with JavaScript).
- **qc-overview**: Qualcomm, [Overview][qc-overview], same guide. Tile rendering, FlexRender, concurrent binning, shaders.
- **qcom-binning**: Khronos, [`QCOM_binning_control`][qcom-binning]. [`QCOM_tiled_rendering`][qcom-tiled].
- **samsung**: Samsung, [OpenGL ES Usage Recommendations][samsung]. Vendor-neutral on GPU; orphaning cost.
- Imagination, [Do Not Update Data Buffers Mid-Frame][img-midframe]; [VBOs in OpenGL ES][img-vbo]; [Optimising Vertex and Index Buffers][img-vb];
  [VAOs and UBOs][img-vao]; [The Parameter Buffer][img-pb]; [Render Passes][img-rp]; [Efficient Sprite Rendering][img-sprite]; [glClear and glColorMask][img-clear];
  [Do Perform Clear][img-clear-rule]; [Uploading Textures][img-tex]; [Demystifying Precision][img-precision]; [Sorting Geometry][img-sort]; [Z Pre-pass][img-zpre];
  [Synchronisation][img-sync-topic]; [Do Not Force Synchronisation][img-sync]; [Draw Call Size][img-drawsize]; [Multiple Render Targets][img-mrt];
  [Alpha Blend][img-blend]; [Discard][img-discard]; [HSR Efficiency][img-hsr]; [Per-Tile Rasterization][img-tile]; [Further TBDR Details][img-further].
- Imagination staff: [Beets, deferred rendering][img-beets]; [Beets, tiling][img-beets-tiling]; forum on [ParamBufferSize][img-pb-forum], [kicking renders][img-kick],
  [changing triangle set][img-fast].
- Apple (all retired, OpenGL ES deprecated): [Working with Vertex Data][apple-vertex]; [Application Design][apple-design]; [Tuning Your OpenGL ES App][apple-perf];
  [Hardware Platform Guide][apple-hw]; [GPU table][apple-gpus]; [Metal Triple Buffering][apple-triple].
- Khronos, [glBufferSubData][khr-subdata].

Driver source (commits at the top):

- Mesa: `fd/freedreno_resource.c`, `fd/freedreno_autotune.c`, `fd/freedreno_batch.c`, `fd/freedreno_draw.c`, `fd/freedreno_context.c`, `fd/a3xx/fd3_gmem.c`,
  `src/gallium/auxiliary/util/u_transfer.c`, `src/mesa/main/bufferobj.c`, `src/freedreno/ir3/ir3_compiler.c`, `src/freedreno/common/freedreno_devices.py`,
  `src/imagination/common/device_info/ge8300.h`, `docs/drivers/{freedreno,powervr,asahi}.rst`.
- Linux [`drivers/gpu/drm/msm/adreno/*_catalog.c`][linux-catalog]. KGSL `kgsl_sharedmem.c`, `adreno_dispatch.c`, `adreno-gpulist.h`.

Writeups: Rosenzweig, [The Apple GPU and the Impossible Bug][alyssa-5]. I did not find a Rob Clark writeup covering buffer updates; the source comments are what I rely on.

Engine and workaround source:

- Skia `GrGLCaps.cpp`, `GrGLBuffer.cpp:60`, Chromium `gpu_driver_bug_list.json` entries as numbered and `gpu/command_buffer/service/buffer_manager.cc`, ANGLE
  `renderergl_utils.cpp`, Dolphin `Source/Core/VideoCommon/DriverDetails.{h,cpp}`, PPSSPP `Common/GPU/OpenGL/{GLFeatures,GLRenderManager}.cpp`.
- Godot `drivers/gles3/storage/config.cpp`, `drivers/gles3/rasterizer_canvas_gles3.cpp`, `drivers/gles3/shader_gles3.cpp`, Godot 3.x
  `drivers/gles2/rasterizer_storage_gles2.{h,cpp}`. LÖVE `src/modules/graphics/opengl/StreamBuffer.cpp`. SDL `src/render/opengles2/SDL_render_gles2.c`. miniquad
  `src/graphics/gl.rs`.

Measurements and anecdotes: [gpuinfo][gpuinfo] (reports by id: `displayreport.php?id=N`), [bgfx #706][bgfx-706], [bgfx #897][bgfx-897], [mupen64plus-ae PR 475][gliden],
[our indexed sprite measurements](./indexed-sprite-measurements.md), our Adreno 308 bench (numbers in this document, as given to me; I did not run it).

Secondary: [Wikipedia, Apple silicon][wiki-apple] for chip-to-GPU mapping. Use with care.

[qc-mobile]: https://docs.qualcomm.com/bundle/publicresource/80-78185-2/topics/mobile_best_practices.md
[qc-overview]: https://docs.qualcomm.com/bundle/publicresource/80-78185-2/topics/overview.md
[qcom-binning]: https://registry.khronos.org/OpenGL/extensions/QCOM/QCOM_binning_control.txt
[qcom-tiled]: https://registry.khronos.org/OpenGL/extensions/QCOM/QCOM_tiled_rendering.txt
[samsung]: https://developer.samsung.com/galaxy-gamedev/resources/articles/opengl.html
[img-midframe]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-update-data-buffers-mid-frame.html
[img-vbo]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/vertex-buffer-objects-in-opengl-es.html
[img-vb]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/optimising-vertex-and-index-buffers.html
[img-vao]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/vaos%2C-ubos%2C-transform-feedback-buffers%2C-and-ssbos-in-opengl-es.html
[img-pb]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/the-parameter-buffer.html
[img-rp]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/using-render-passes-and-sub-passes.html
[img-sprite]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/efficient-sprite-rendering.html
[img-clear]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/using-glclear-and-glcolormask-on-powervr.html
[img-clear-rule]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-perform-clear.html
[img-tex]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/uploading-textures-efficiently.html
[img-precision]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/demystifying-precision.html
[img-sort]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/sorting-geometry-effectively-on-powervr.html
[img-zpre]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/z-pre-pass-and-powervr.html
[img-sync-topic]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/synchronisation.html
[img-sync]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-force-unnecessary-synchronisation.html
[img-drawsize]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/determining-optimal-draw-call-size.html
[img-mrt]: https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/using-multiple-render-targets-efficiently.html
[img-blend]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-use-alpha-blend-unnecessarily.html
[img-discard]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-use-discard.html
[img-hsr]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/hidden-surface-removal-efficiency.html
[img-tile]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/per-tile-rasterization.html
[img-further]: https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/further-tbdr-details.html
[img-beets]: https://blog.imaginationtech.com/the-dr-in-tbdr-deferred-rendering-in-rogue/
[img-beets-tiling]: https://blog.imaginationtech.com/a-look-at-the-powervr-graphics-architecture-tile-based-rendering/
[img-pb-forum]: https://forums.imgtec.com/t/parambuffersize-in-powervr-ini/2543
[img-kick]: https://forums.imgtec.com/t/pvr-warning-kicking-render-due-to-frag-buffer-space-691-buffers-c/1668
[img-fast]: https://forums.imgtec.com/t/fastest-way-for-drawing-ever-changing-triangle-set/2858
[apple-vertex]: https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/OpenGLES_ProgrammingGuide/TechniquesforWorkingwithVertexData/TechniquesforWorkingwithVertexData.html
[apple-design]: https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/OpenGLES_ProgrammingGuide/OpenGLESApplicationDesign/OpenGLESApplicationDesign.html
[apple-perf]: https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/OpenGLES_ProgrammingGuide/Performance/Performance.html
[apple-hw]: https://developer.apple.com/library/archive/documentation/OpenGLES/Conceptual/OpenGLESHardwarePlatformGuide_iOS/OpenGLESPlatforms/OpenGLESPlatforms.html
[apple-gpus]: https://developer-mdn.apple.com/library/archive/documentation/DeviceInformation/Reference/iOSDeviceCompatibility/HardwareGPUInformation/HardwareGPUInformation.html
[apple-triple]: https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/MTLBestPracticesGuide/TripleBuffering.html
[khr-subdata]: https://registry.khronos.org/OpenGL-Refpages/es3.1/html/glBufferSubData.xhtml
[linux-catalog]: https://github.com/torvalds/linux/tree/6628e7d4c6b25c8d18f1345e3a20d21829aae7e4/drivers/gpu/drm/msm/adreno
[mesa-pvr]: https://gitlab.freedesktop.org/mesa/mesa/-/blob/edd24d050c7712227ab547a9e3bdac60f5ecbf42/docs/drivers/powervr.rst
[alyssa-5]: https://alyssarosenzweig.ca/blog/asahi-gpu-part-5.html
[gpuinfo]: https://opengles.gpuinfo.org/listreports.php
[bgfx-706]: https://github.com/bkaradzic/bgfx/issues/706
[bgfx-897]: https://github.com/bkaradzic/bgfx/issues/897
[gliden]: https://github.com/mupen64plus-ae/mupen64plus-ae/pull/475
[wiki-apple]: https://en.wikipedia.org/wiki/Apple_silicon
