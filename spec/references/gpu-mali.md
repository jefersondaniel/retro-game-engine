# Arm Mali GPUs: Reference for a Batched 2D Renderer

Practical notes on Mali Utgard, Midgard, Bifrost, Valhall and 5th Gen for
renderer decisions on this engine's GLES2/WebGL1 baseline. Researched
2026-11-03.

**Evidence labels.** Every important claim carries one:

- **[documented]**: Arm says so.
- **[source-verified]**: read in driver or engine source. This applies to the
  source that was read: Mesa, the kernel side of Arm's drivers, or an engine. It
  never proves what Arm's closed user-space driver (`libGLES_mali.so`) does.
- **[measured]**: someone published numbers, or we measured them.
- **[RE]**: reverse-engineering writeup by the open driver's authors. Not vendor text, and not code read here.
- **[inferred]**: reasoning from the above. Not a fact.
- **unverified**: no source found. Treat as a question.

**The central limit of this document.** Arm's user-space GLES driver is closed,
so what it does on a given call is known only from what Arm publishes, from the
kernel interface beneath it, and from black-box measurement. Mesa's lima and
panfrost are different drivers on the same hardware.

**Pinned sources.** Short names used in citations below; URLs are in
[Sources](#sources).

| Name | Commit | Notes |
|---|---|---|
| `mesa` | `edd24d050c77` | sparse clone at `.references/mesa` |
| `linux` | `6628e7d4c6b2` | `drivers/gpu/drm/{lima,panfrost}` |
| `rk-kernel` | `f39b590ea11d` | rockchip-linux/kernel `develop-4.19`: Arm's GPL kernel drivers. `utgard/` means `drivers/gpu/arm/mali400/mali/linux/`, `midgard/` means `drivers/gpu/arm/midgard/`. Not the driver version on any of our test devices. |
| `chromium` | `0f91637efc2b` | |
| `skia` | `942afe3464d6` | |
| `angle` | `0c9e4e1e8d83` | |
| `filament` | `54c63c431977` | |
| `webrender` | `e1c924ebad9f` | servo/webrender mirror |
| `godot` | `b251066` (4.x), `5e52fb7dc105` (3.x) | |
| `love` | `ef388d4371f5` | |
| `sdl` | `d6fbbbe14dd` | |

---

> **Later measurements.** Our capacity sweep and strategy comparisons are in
> [`geometry-upload-measurements.md`](./geometry-upload-measurements.md). They
> answer several questions left open here: on Mali-450 a small partial update costs
> on-CPU time proportional to the buffer's capacity (about 14 ms per MB), which rules
> out a wait bounded by one refresh, and replacing a store at its exact size avoids it.

## Use this when

Read this before changing how the renderer streams vertices and indices, how it
retains geometry between frames, how it orders render targets, or how it treats
`highp` and texture coordinates.

The short version:

1. All Mali GPUs defer rendering, and on Android about three frames can be in
   flight. A buffer you update was probably read by a frame the GPU has not
   finished. [documented]
2. Updating part of such a buffer is the expensive case in Arm's guidance: the
   driver either stalls or allocates a new version and copies the untouched
   bytes. Copy cost then follows the buffer's capacity, not the bytes you sent.
   [documented]
3. Arm recommends replacing whole buffers with `glBufferData`, or cycling N
   buffers. [documented]
4. Our Mali-450 numbers match that shape, but they don't yet separate a copy
   from a stall. See [Reading our measurements](#5-reading-our-measurements).
5. Mapped GPU memory is write-combined or uncached for the CPU on low-end parts,
   so anything that reads it (a preservation copy, an index scan) runs at a
   small fraction of normal memory speed. [documented, source-verified, measured]
6. Utgard fragment shaders are FP16 only. Sample textures directly from a varying
   to keep the FP24 path. [source-verified, measured]

## Generations at a glance

| Architecture | Example GPUs | API, Arm driver | API, Mesa | Shader core | Key constraints for us |
|---|---|---|---|---|---|
| **Utgard** | 400, 450, 470 | GLES 2.0 | lima: GLES 2.0 (400, 450; 470 unsupported) | Separate vertex (GP) and fragment (PP) processors | Fragment FP16 only. No vertex texture units in lima. No FPK. CPU mappings write-combined. Fixes the GLES2 baseline. |
| **Midgard** | T6xx, T7xx, T8xx | T720: GLES 3.1. T760 and later: GLES 3.2, Vulkan 1.0 | panfrost: T600, T620, T720 GLES 2.0; T760, T8xx GLES 3.1 | Unified, tripipe, vector | T720 and T820 are cut-down parts. FPK from T620. No AFBC on T720. Many driver workarounds in engines. |
| **Bifrost** | G31, G51, G52, G71, G72, G76 | GLES 3.2, Vulkan 1.x | panfrost: GLES 3.1 | Unified, scalar, 4 or 8 wide warps | IDVS: separate position data helps. Hardware coherency optional, chipset dependent. |
| **Valhall** | G57, G68, G77, G78, G310, G510, G610, G710, G715 | GLES 3.2, Vulkan 1.x | panfrost: GLES 3.1 | Unified, scalar, 16 wide warps | FBO switches flush in `glBindFramebuffer`. Index bounds not needed by panfrost (v9+). |
| **5th Gen** | G720, G620, G725, G925 and later | GLES 3.2, Vulkan | panfrost: GLES 3.1 | Unified | Deferred vertex shading, Fragment Prepass from G725 and G925. Well above our baseline. |

Sources: [Arm GPU comparison sheet (2022)][sheet] for Midgard through Valhall,
[Arm Mali-400][m400] and [Mali-450][m450] overviews, Mesa
`docs/drivers/lima.rst` and `docs/drivers/panfrost.rst`, [BP §3.4][bp]. Arm's
sheet starts at T720, so T600 to T628 and Utgard are not in it. Note the
disagreement on T720: Arm's sheet lists GLES 3.1, panfrost exposes GLES 2.0. A
GLES2 context works either way.

---

## 1. The model every generation shares

**Deferred, two-pass rendering.** "It first executes all of the geometry
processing, and then executes all of the fragment processing"
([Abstract Machine 2, 2014][am2]), per render target. Tiles are 16x16 in that
post, and "usually 16x16 pixels or more" in the 2025 guide ([BP §6.3][bp]).
[documented] lima divides the framebuffer by 16 on Utgard
(`mesa: lima_job.c:75-76`). [source-verified]

**Geometry and fragment work are scheduled separately.** "Arm tile-based GPUs
... have two independently scheduled hardware slots" ([BP §3.9][bp]). [documented]
The Linux panfrost driver maps fragment jobs to JS0 and vertex/tiler jobs to JS1
(`linux: panfrost_job.c:113-118`). lima has separate GP and PP pipes.
[source-verified]

**Pipelining.** The driver keeps a backlog across a "three-stage pipeline of: CPU
processing, geometry processing, and fragment processing stages"
([Abstract Machine 1][am1]). The latency is "typically 3 for a system such as
Android", and "there is no easy way to determine the pipeline length of an
application" ([Mali Performance 6, 2015][mp6]). [documented] When the display
side falls behind, the CPU blocks "inside an EGL or OpenGL ES API function until
the display consumes a pending buffer" ([Abstract Machine 1][am1]). [documented]
That call is not necessarily `eglSwapBuffers`, which matters when reading
per-call timings. [inferred]

**Blending.** Blending reads the tile buffer on-chip, so it is cheap per layer in
bandwidth ([BP §7.9][bp], [Mali-400][m400]).
[documented] It still shades every layer, and it disables early ZS and FPK.
[BP §7.9][bp] names "user interfaces and 2D games that use multiple layers of
sprites" as the case this hurts. [documented]

---

## 2. Per generation

### 2.1 Utgard: Mali-400, 450, 470

**Rendering.** One geometry processor (GP) plus a polygon list builder (PLBU),
then fragment processors (PP) per tile. The GP vertex-shades the whole
`[min_index, max_index]` range of each indexed draw, not only referenced
vertices: lima issues `VS_CMD_DRAW(max - min + 1, ...)` and allocates output
space for that count (`mesa: lima_draw.c:328`, `:955`). "Mali Utgard GPU always
need min/max index info for index draw" (`mesa: lima_draw.c:1096`).
[source-verified] Since this sits in the hardware command, the closed driver has
to supply the range too. [inferred] Arm confirms a rescan in its own driver in
general terms ([BP §5.2][bp]). [documented]

**Shader core.**

- PP: "VLIW vec4 ... FP16-only"; GP: scalar VLIW; a 450 can have up to 8 PP and
  up to 2 GP ([Lima talk, XDC 2019][lima-talk]). [RE]
- `highp` in a fragment shader has no effect. Integers lower to FP16. "There is a
  higher precision (FP24) path for texture lookups, if there is *no* math
  performed on texture coordinates obtained from varyings"
  (`mesa: docs/drivers/lima.rst`). [RE]
- We reproduced this: at `mediump`, a computed coordinate sampled wrong texels in
  textures wider than about 2048, and sampling the varying directly matched pixel
  for pixel. A palette lookup was not slow as long as the coordinate came straight
  from a varying ([indexed-sprite-measurements.md](./indexed-sprite-measurements.md)).
  [measured]
- Skia flags `fHasLowFragmentPrecision` for Mali-4xx (`skia: GrGLCaps.cpp:1146`)
  and avoids `dFdx` there because of a driver bug (`:4442`). [source-verified]

**Limits.** In lima: 4096 maximum texture (`LIMA_MAX_MIP_LEVELS 13`), 16 fragment
samplers, 13 varyings including `gl_Position` (`lima_context.h:73`), no sampler
capability in the vertex stage, 2048 vec4 of fragment uniforms and 304 of vertex
uniforms (`lima_screen.c:108-138`). NPOT is on. [source-verified] The closed
driver's values are unverified; query them at runtime and don't hard-code lima's.
One dump of a Mali-400 driver lists `GL_OES_texture_npot`,
`GL_EXT_discard_framebuffer` and `GL_OES_mapbuffer` ([extension dump][extdump]),
with driver and Android version unknown. [measured, weak]

**Memory.**

- Unified memory, no CPU coherency. New pages are explicitly cleaned from CPU
  caches with `dma_map_page`, one page at a time, and are allocated `__GFP_ZERO`,
  with a recycling pool in front (`rk-kernel: utgard/mali_memory_os_alloc.c:175-236`).
  [source-verified]
- **All CPU mappings are write-combined**: `vma->vm_page_prot =
  pgprot_writecombine(...)`, unconditionally (`rk-kernel: utgard/mali_memory.c:226`).
  [source-verified, kernel only; the closed user side cannot change this mapping
  in that tree]
- The kernel has **page-level copy-on-write**: `_mali_ukk_mem_cow` shares pages
  outside a modified range and allocates new ones inside it, then maps every page
  into the GPU MMU (`utgard/mali_memory_cow.c:104-181`,
  `mali_memory_manager.c:785-900`). Writes to a COW mapping can fault one page at a
  time and copy on demand (`mali_memory.c:80-100`,
  `mali_memory_cow.c:704`). [source-verified] Whether the closed user-space driver
  uses this for `glBufferSubData` is unverified, and the driver version on our
  test device may differ from this tree.
- L2 cache 8 to 256 KB on 400, 8 to 512 KB on 450, with an AXI interface
  ([Mali-400][m400], [Mali-450][m450]). [documented] Bus width and bandwidth depend
  on the SoC. One lima boot log reports a 128-bit external bus on one board, seen
  only in a search excerpt. unverified

**API.** GLES 2.0 only, so there is no `glDrawRangeElements`, `glInvalidateFramebuffer`,
fences in core, PBOs or base-vertex draws. `OES_vertex_array_object` is present
on "most" 400s, "but a few don't" (`filament: OpenGLContext.cpp:329-330`).
[source-verified]

**Driver bugs engines work around.** Discarding the framebuffer corrupts on
Mali-4xx on Android and breaks WebGL on Linux (Chromium entries 105 and 111);
context-loss recovery often fails (119); Mali-4xx errors on zero-sized buffers
(24); `EGL_KHR_fence_sync` testing was broken on some Mali ES2 phones (157), all
in `chromium: gpu/config/gpu_driver_bug_list.json`. Skia reports wrong
`glBlitFramebuffer` results (`GrGLCaps.cpp:4043-4052`). [source-verified]

**No FPK.** "All Arm GPUs since the Mali-T620 GPU include" FPK
([BP §3.4][bp]), so Utgard does not. [documented, inferred for Utgard] Overdraw on
Utgard is paid in full unless early depth rejects it.

### 2.2 Midgard: T6xx, T7xx, T8xx

**Rendering.** Job chains of vertex, tiler and fragment jobs
([Panfrost XDC 2018][pan-xdc]). T720 and T820 have a simplified tiler "with no
support for hierarchical tiling", a single framebuffer descriptor, and texture
registers merged into other register spaces; "minimizing size is more important
than maximizing performance" ([Opening up T720][t720]). [RE]

**Shader core.** Unified: "only a single type of shader core exists in the
design". A tripipe of arithmetic, load/store and texture pipes, with one thread per
vertex or fragment and "two arithmetic pipelines" on most parts, three on T880
([Abstract Machine 3][am3]). [documented] `highp` works in fragment shaders.
One bilinear texel and one pixel per clock per core ([sheet][sheet]). [documented]

**Memory.**

- Vulkan on Midgard exposes uncached-coherent and cached-incoherent types, no
  cached-coherent type ([BP §4.5][bp]). For GLES, "reads are expensive for mapped
  buffers because they are uncached on the CPU" ([BP §4.4][bp]). [documented]
- The kbase kernel driver maps as write-combined unless the allocation asks for
  `BASE_MEM_CACHED_CPU` (`rk-kernel: midgard/mali_kbase_mem_linux.c:1752-1760`).
  [source-verified] So the closed driver can choose per allocation, and which it
  picks for GL buffers is unverified. No COW interface comparable to Utgard's
  appears in the three kbase memory files read (`mali_kbase_mem.c`,
  `mali_kbase_mem_linux.c`, `mali_base_kernel.h`). [source-verified, within those files]

**API.** See the table. T720 has no GLES 3.2, no Vulkan and no AFBC or MRT;
T760 and later have them ([sheet][sheet]). [documented]

**Driver bugs engines work around.** WebRender avoids partial render-target
updates on Midgard and Bifrost, avoids `glClear` regions on alpha targets on
Midgard, disables `glCopyImageSubData` on all Mali because it stalls on T-series,
and needs null-terminated shader source on T628, T720 and T760 (`webrender:
webrender/src/device/gl.rs`). Filament disables `glFlush` and shared-context draws
on Mali-T (`filament: OpenGLContext.cpp`, `initBugs`). Chromium reports a crash on
T8x in `glTexImage2D` (312). [source-verified]

### 2.3 Bifrost: G31, G51, G52, G71, G72, G76

**Rendering.** Index-Driven Vertex Shading: positions first, then "varyings of
vertices of primitives which have survived culling" ([BP §5.6][bp]). [documented]
Earlier GPUs "processed all of the vertex shading before tiling"
([Abstract Machine 4][am4]). [documented] For an all-on-screen sprite renderer the
culling saving is small. [inferred]

**Shader core.** Scalar programs on quad-vectorized hardware, 64 32-bit registers,
native `int8`, `int16`, `fp16` ([Abstract Machine 4][am4]). Warp width 4 on G71,
G72, G31, G51, and 8 on G52, G76 ([sheet][sheet]). 256 tile bits per pixel from
G72 ([sheet][sheet]). [documented]

**Memory.** Adds cached-coherent memory "if the chipset supports the hardware
coherency protocol" ([BP §4.5][bp]). [documented] In the kernel, panfrost maps
write-combined by default, unless the device is coherent or the BO asks for cached
mappings (`linux: panfrost_gem.c:460-478`), for Midgard and later alike. [source-verified]

**Index bounds.** panfrost still computes min/max before v9
(`mesa: pan_cmdstream.c:3388-3395`). An Arm-driver report on G52: "a call to
`glDrawElements*` without a range makes the driver scan the indices to find
min/max", and caches the result in a per-buffer dictionary that only grew: one
live 320 MB allocation under `gles_buffer_cache_insert`, fixed by passing the range
with `glDrawRangeElementsBaseVertex` ([ARMSX2 PR 781][armsx2], Galaxy A12, r38p1).
[measured, single device]

### 2.4 Valhall: G57, G68, G77, G78 and later

**Shader core.** 16 wide warps, same top-level structure as Bifrost
([sheet][sheet], [Valhall shader core guide][valhall]). Doubled texel rate from G57
and G77 (4 texels per clock). [documented] Accelerated FP16 and R11G11B10 blending
([BP §7.9][bp]). [documented]

**Render targets.** "On Valhall, it is especially important to minimize FBO
switching as the driver does a flush in `glBindFramebuffer()`" ([BP §7.2][bp]).
[documented]

**Index bounds.** panfrost skips min/max from v9, using index count to estimate
vertex count (`mesa: pan_cmdstream.c:3388-3392`). [source-verified] The 180 MB
intermediate geometry limit applies "before the Mali-G77" ([BP §5.4][bp]). [documented]

**Driver bugs engines work around.** Invalidating render targets corrupts images
on Valhall drivers `v1.r36p0` and later, per WebRender (`gl.rs`, bug 1787520).
Chromium flushes queries before FBO changes (488). ANGLE defers buffer deletes on
all Mali (`angle: renderergl_utils.cpp:2698`). [source-verified]

**Command stream.** G310, G510, G610 and later (panfrost v10+) use the CSF command
stream rather than job manager (`mesa: pan_csf.c` and `docs/drivers/panfrost.rst`).
[source-verified] Effect on GLES buffer updates in the closed driver: unverified.

### 2.5 5th Gen: G720, G620, G725, G925 and later

Deferred vertex shading is a listed geometry-pipeline feature ([Arm 5th Gen
announcement][gen5]), with a vendor demo figure of 31% less write bandwidth.
Fragment Prepass arrives with G725 and G925 and removes overdraw "not sensitive to
application draw order" ([BP §3.4][bp]). [documented] Nothing here changes baseline
decisions; these GPUs have ample CPU and bandwidth for a batched 2D renderer.
[inferred] Mechanics of DVS: unverified.

---

## 3. Buffer updates

### 3.1 What Arm says (all generations)

- A pending draw "effectively places a modification lock" on a resource
  ([MP6][mp6]). The driver must then either drain or ghost: "either draining the
  pipeline until the lock is released, or creating a new ghost copy of the resource
  to contain the modifications" ([BP §8.1][bp]). [documented]
- **Ghosting**: "the Arm GPU driver avoids blocking and waiting ... the driver
  creates a new version of the resource". This "requires memory allocation for the
  new resource, and the cleaning up of the ghost resource". "If the update is not a
  total replacement, then a data copy from the old resource into the new one is also
  required." ([BP §3.10][bp]) [documented]
- Partial `glBufferSubData` "can force the driver to both allocate a 'ghost'
  resource and a memcpy of the parts which have not been replaced" (Peter Harris,
  [forum reply on a Mali-400 MP4 thread][forum]). [documented]
- Drain case: "Do not use `glBufferSubData()` to modify buffers that are still
  referenced by pending commands. Practically this means not calling it more than
  once every frame or two for any given buffer. A second call can stall the GPU until any
  updated objects are through the rendering pipeline." ([BP §8.1][bp]) [documented] Harris adds that ghosting isn't possible for imported
  memory, where "the driver tends to block" ([MP6][mp6]).
- Recommendations ([BP §8.1][bp], [§3.10][bp], [MP6][mp6]): cycle N buffers; "perform
  complete buffer replacement instead of partial buffer replacement ... using
  `glBufferData()`"; use `MAP_UNSYNCHRONIZED` when available; do most updates "in a
  single block ... ideally before any rendering to a FBO"; keep volatile data apart
  from static data. [documented]
- "If a large buffer is used by `glBufferSubData()`, bind the buffer as
  `GL_PIXEL_UNPACK_BUFFER`" ([BP §8.1][bp]). [documented] The guide gives no reason,
  and the target needs GLES 3. Why this helps is unverified.
- **Round robin size**: one copy "for each frame of latency", typically 3 on Android.
  To check, `glFenceSync` after a draw, and if `glClientWaitSync` returns
  `GL_TIMEOUT_EXPIRED` add a version ([MP6][mp6]). [documented]
- `GL_MAP_INVALIDATE_RANGE` and `GL_MAP_INVALIDATE_BUFFER` "can trigger the creation
  of a resource ghost on some Arm GPU driver versions" ([BP §3.6, §3.10][bp]).
  [documented]

**What Arm doesn't say.** The guide contains no `GL_STREAM_DRAW`, `GL_DYNAMIC_DRAW`
or `GL_STATIC_DRAW` advice (searched text of issue 10), and [MP6][mp6] doesn't
discuss `glBufferData` or hints either. No document found separates this behaviour
by generation, says when the driver ghosts versus drains, or mentions Utgard
specifically apart from the forum thread. Generation-specific claims about the
closed driver are therefore unverified.

### 3.2 Behaviour per driver

Case: a buffer read by a previous frame the GPU has not finished.

| Call | Arm driver (closed) | lima (Utgard) | panfrost (Midgard and later) |
|---|---|---|---|
| Partial `glBufferSubData` | Ghost + copy, or drain. Choice undocumented. [documented] | **Flush and wait.** `lima_flush_job_accessing_bo` + `lima_bo_wait(..., INFINITE)`. No ghost. `lima_resource.c:608-617` [source-verified] | Read only by already-submitted jobs: **flush and wait**. Read by the current unflushed batch: new BO + **memcpy of the whole BO**, "often faster to copy the whole BO than to flush and split the frame". Writes to never-written ranges skip sync. `pan_resource.c:1631-1636,1649-1733` [source-verified] |
| `glBufferSubData` covering the whole buffer | Total replacement, no copy. [documented, inferred for this call] | New BO, no copy, via `PIPE_MAP_DISCARD_WHOLE_RESOURCE`. `u_transfer.c:25-26`, `lima_resource.c:592-606` [source-verified] | Same, `pan_resource.c:1642-1646,1672-1716` [source-verified] |
| `glBufferData(data)`, same size and usage | Total replacement. [documented] | `buffer_subdata` with discard-whole. `bufferobj.c:315-329` [source-verified] | Same. [source-verified] |
| `glBufferData(NULL)`, orphan | Unverified. Harris's text covers ghosts, not orphaning. | New resource: neither driver sets `caps.invalidate_buffer`, so `bufferobj.c` reallocates. [source-verified] | Same. [source-verified] |
| Map, unsynchronized | Per [BP §8.1][bp] the right bypass. GLES 3 or `EXT_map_buffer_range` only. | No sync. `lima_resource.c:608` [source-verified] | No sync. `pan_resource.c:1649` [source-verified] |
| CPU mapping | Uncached or write-combined per [BP §4.4][bp] | Write-combined, `lima_gem.c:235` [source-verified] | Write-combined by default, `panfrost_gem.c:460-478` [source-verified] |
| New-BO cost | Unverified in user space. Kernel: per-page mapping, pool, `rk-kernel` above | BO cache 4 KB to 4 MB buckets, `lima_screen.h:58-59` [source-verified] | BO cache, `pan_bo.c:177-215` [source-verified] |
| Usage hint effect on buffers | Unverified, undocumented | None in `lima_resource.c`. [source-verified] | None for buffers: `STREAM` only steers texture layout, `pan_resource.c:556,685,704`. [source-verified] |

**Two consequences of this table.**

1. **The open drivers stall where Arm's guide describes ghosting.** A frame-start
   partial `glBufferSubData` on lima or panfrost, after the previous frame was flushed
   by the swap, blocks until the GPU finishes that frame. Performance results on one
   driver stack don't transfer to the other. [source-verified for Mesa; closed driver
   unverified]
2. **The same partial write is much cheaper if nothing has read the buffer since it
   was last written**, on every driver. A second write in the same frame before any
   draw: no pending reader on the new version. [inferred from the rules above, not
   measured]

### 3.3 Sources that disagree

- **Dolphin** (2018): Mali drivers "just ignore the `GL_MAP_UNSYNCHRONIZED_BIT` flag"
  and "just stall with `glBufferSubData`". Allocating a new buffer per draw with
  `glBufferData` was "still a factor 10 speedup compared to stalling the GPU" on ES 3.2
  Mali ([Dolphin PR 6403][dolphin]). The same thread reports it **slower** on Galaxy S8
  (40-50 down to about 30 FPS) and Mate 9, and little change in-game on T830. [measured,
  anecdotal, mixed] This contradicts Arm's "avoids blocking" and its advice to use
  `MAP_UNSYNCHRONIZED`.
- **Mali-400 MP4 forum thread**: a poster's GLES2 demo sped up moving from
  `glBufferSubData` to `glBufferData`, and the same change did nothing in another
  renderer ([forum][forum]). [measured, anecdotal]
- **Chromium and Skia avoid buffers altogether.** Chromium entry 2, "ARM driver doesn't
  like uploading lots of buffer data constantly", makes `GL_STREAM_DRAW` buffers use
  client-side arrays on ARM Android (`chromium: gpu_driver_bug_list.json`,
  `gpu/command_buffer/service/buffer_manager.cc:360`), because of slowness and running
  out of memory: "they can't delete it immediately when you upload new data"
  ([Chromium CL][cl]). Skia: "SGX and Mali GPUs have tiled architectures that have trouble
  with frequently changing VBOs. We've measured a performance increase using non-VBO vertex
  data for dynamic content" (`skia: GrGLCaps.cpp:507-522`). [source-verified] Arm instead
  says "Do not use client-side index buffers", because they allocate storage, copy, and
  scan ([BP §5.2][bp]). [documented] Arm says nothing in that guide about client-side
  vertex arrays. WebGL1 forbids client-side arrays.
- **Deleting and recreating** VBOs: a Qualcomm write-up seen only in a search excerpt
  reported a client-side approach cutting Skia frame time 40-50%, and a large hitch when
  Mali reclaimed deleted VBOs. The page no longer loads. unverified

### 3.4 What other engines do

| Engine | Stream strategy | Reference |
|---|---|---|
| **SDL** GLES2 | **8 VBOs** cycled; `glBufferData` when growing, else `glBufferSubData` from offset 0. "cycle through a few VBOs so the GL has some time with the data" | `sdl: src/render/opengles2/SDL_render_gles2.c:193,1424-1437` |
| **LÖVE** on GLES | **Client memory** for stream vertices and indices on every non-core-profile context, which includes all GLES: `coreProfile` is false unless desktop GL 3.2+ reports the core bit. A separate fixed quad index buffer (`createQuadIndexBuffer`). | `love: src/modules/graphics/opengl/StreamBuffer.cpp:43-88,511,547-550`, `opengl/OpenGL.cpp:168-175`, `opengl/Graphics.cpp:357` |
| **LÖVE** on core profile | `glBufferData(NULL)` once per frame, then `glBufferSubData` at a growing offset, unless persistent mapping is available. Comment: mapping stalls on most drivers with a command thread. | `love: StreamBuffer.cpp:90-191,533-548` |
| **Godot 3** GLES2 batcher | `glBufferData(data)` sized to the batch; optional NULL first; `STREAM` vs `DYNAMIC` exposed as "experimental" settings. Doc: orphaning "can be important to avoid stalling on some hardware" | `godot 3.x: drivers/gles2/rasterizer_canvas_gles2.cpp:64-85`, `doc/classes/ProjectSettings.xml:1479-1488` |
| **Godot 4** GLES3 | A rotated pool of per-frame buffers guarded by `glFenceSync` (waits up to 100 ms if the next is still busy), `glBufferSubData` at a growing offset in each, whole-buffer `glBufferData` for state | `godot: drivers/gles3/rasterizer_canvas_gles3.cpp:118-140,377,568-572,672` |
| **Filament** | `glBufferData` when the update is the whole buffer: "it looks like it's generally faster (or not worse)"; "`glBufferSubData()` could be catastrophically inefficient if several are issued during the same frame" | `filament: OpenGLDriver.cpp:3430-3438` |
| **Chromium, Skia** | Client-side arrays for dynamic data on Mali | above |

None of these keeps one long-lived buffer and patches part of it each frame. They replace
whole stores, write fresh ranges of an orphaned store, rotate buffers, or bypass buffers.
Patching the tail of a retained buffer is the pattern our layer-run cache uses
([ADR 0044](../adr/0044-cached-layer-runs.md)), so it has no precedent among the engines read.
[source-verified for these engines] Three of them (Chromium, Skia, LÖVE) use client memory
for dynamic geometry on GLES, which is a stronger precedent than Arm's guide suggests.

### 3.5 Alternatives compared

Costs are qualitative; numbers exist only where cited.

| Strategy | CPU on call | Memory | GPU reference safety | Hosts | Evidence |
|---|---|---|---|---|---|
| Partial `glBufferSubData`, large buffer | Follows capacity or stalls | 1 store + ghosts | Driver handles | All | Arm says avoid; our Mali-450 numbers |
| Whole-store `glBufferData(data)`, sized to the frame | Allocation + bytes written | 1 store + ghosts, churn | Driver handles | All | Arm recommends; Godot 3, Filament |
| Orphan (`NULL`), then `glBufferSubData` | Allocation + bytes written; capacity-proportional allocation possible | 1 store + orphans, churn | Driver handles; later partial writes in the same frame hit a busy store if draws intervened | All | LÖVE; closed driver unverified; OOM risk noted by Chromium CL |
| Round robin N buffers, `glBufferSubData` | Bytes written, if N exceeds the real latency | N stores | Must exceed the real latency or the cost returns | All | Arm recommends; SDL (8). With partial updates each buffer needs its own dirty tracking. [inferred] |
| Map unsynchronized | Bytes written, no allocation | App manages | App must fence or round robin | ES 3 / `EXT_map_buffer_range` only; not WebGL1 | Arm recommends; Dolphin says the flag was ignored in 2018 |
| `glMapBufferOES` | Unverified, no range, no unsynchronized flag | | Driver handles | Where exposed | Listed on a Mali-400 dump; no cost data |
| Client-side arrays | Copy at each draw of the touched range. Size unverified. | Host memory | Safe by definition | GLES2 only; not WebGL1, not core GL | Chromium, Skia, LÖVE; Arm warns for indices |
| Many small buffers vs one large | Shrinks the unit of ghost and copy; adds buffer binds and attribute respecification | Sum of stores | Driver handles; untouched buffers pay nothing | All | Arm "volatile separated from static"; forum practice "small buffers and triple buffering" (non-staff) |

**`glVertexAttribPointer` and buffer binds.** No Arm figure found; unverified on the
closed driver. lima rebuilds attribute descriptors on every draw regardless, because
they embed `min_index` (`mesa: lima_draw.c:832-866,1053`). [source-verified] Without
VAOs, a buffer switch respecifies all attributes. [inferred] Filament reports that
Mali VAOs don't keep the element array binding
(`vao_doesnt_store_element_array_buffer_binding`). [source-verified]

---

## 4. Other costs a 2D batched renderer pays

**Draw calls.** "For OpenGL ES, aim for fewer than 500 draw calls per frame", approximate
and dependent on the chipset; "do not request many small draw calls" ([BP §3.2][bp]).
[documented] "Draw call runtime costs are higher on OpenGL ES than on Vulkan". [documented]

**State changes.** "Removing redundant `glEnable()` and `glDisable()` calls" is recommended
([BP §3.1][bp]). [documented] No per-call figure found. unverified

**Index buffers.** All [documented] in [BP §5.2][bp]:

- "Do not modify the contents of index buffers. Doing so causes the driver to rescan the
  index buffer to determine the active index range."
- "Use `glDrawRangeElements()` for volatile resources." GLES 3 only.
- "Do not use client-side index buffers."
- "Do not use indexed draws for simple geometry which has no vertex reuse, such as simple
  quads or point lists." Sprite quads with 4 vertices do reuse two, so this is arguable
  for us. [inferred]

Supporting evidence:

- lima and panfrost cache min/max per buffer and drop it on writes, and only for buffers
  created as index buffers (`mesa: lima_resource.c:663-670,781`; `lima_draw.c:1110-1122`;
  `pan_helpers.c:128-146`). [source-verified]
- On lima, creating index buffers via `GL_ARRAY_BUFFER` made each draw read all indices
  from uncached memory: about 0.12 ms per 1000 vertices on an Allwinner A33, down to 0.006
  after the fix ([Luanti issue][luanti]). [measured, single device]
- Scanning hits write-combined memory, so it inherits the slow read rates in
  [§5](#5-reading-our-measurements). [inferred]
- For an indexed draw on Midgard and Bifrost, memory is sized by the span from lowest to
  highest index, and "a single draw call covering the two triangles only allocates the
  memory once" ([BP §5.4][bp]). [documented] Keep indices local to each draw.

**Attribute layout.** "Do not pad interleaved vertex buffer strides up to the power-of-two",
and on Bifrost and later a separate position buffer helps culling ([BP §5.6][bp]).
[documented] 2D sprites cull little, so don't split buffers for this reason alone. [inferred]

**Varying precision.** `mediump` suffices for "texture coordinates for non-tiled textures
that go up to 512x512 pixels"; large textures need `highp` ([BP §5.7][bp]). Varyings are
written to main memory before fragment shading, so precision costs bandwidth. [documented]

**Overdraw and blending.** "Render opaque objects with blending disabled"; "do not just set
alpha to 1.0 in the fragment shader"; "consider splitting large UI elements into opaque and
transparent portions" ([BP §3.4, §7.9][bp]). FPK kills running threads only when a later
thread writes opaque data at that pixel, from T620 on ([Killing Pixels][fpk], [BP][bp]).
[documented] "Mali Performance 7: Accelerating 2D rendering using opaque pixels" exists but
could not be retrieved at any URL tried. unverified

**Render targets and tile load/resolve.**

- "Do not switch back and render to the same FBO multiple times in a frame" ([BP §7.2][bp]);
  this forces an "incremental render" with a "+400% bandwidth penalty" for 32-bit color and
  D24S8 ([Mali Performance 2][mp2]). [documented]
- Clear every attachment at the start of a pass. "To clear the tile memory quickly, clear
  the entire content of the attachment" with writes not masked ([BP §7.2][bp]). A scissored
  clear doesn't drop old state: "we can only completely drop the render state when it applies
  to whole surfaces" ([MP2][mp2]). [documented]
- Invalidate at the end of the pass, "before changing the framebuffer binding", not next
  frame; `glDiscardFramebufferEXT` is the GLES2 path ([BP §7.2][bp], [MP2][mp2]). [documented]
- **Disagreement**: Arm says "all Mali drivers support" discard ([MP2][mp2]), while Chromium
  disables it on Mali-4xx for corruption and on some Mali for scrolling (entries 44, 105,
  111), and WebRender disables invalidate on recent Valhall drivers. Test on the device; don't
  assume. [source-verified]
- Do not use `glFlush` to split passes ([BP §3.6][bp]). [documented]

**Readback.** `glReadPixels` is listed as synchronous and to be avoided; use a PBO where
available ([BP §3.6][bp]). "`glReadPixels()`, `glCopyTexImage()` and `glTexSubImage()` cause the
entire image to be rendered if there are queued texture references" ([BP §2.2][bp]). [documented]
GLES2 has no PBO. A readback on Utgard is a full drain. [inferred]

**Textures.**

- `glTexSubImage` on a texture referenced by an in-flight draw is the same ghost or drain
  case ([MP6][mp6], [BP §3.6][bp]). [documented] We measured this: one shared palette texture
  rewritten between draws cost 3.3 times as much on Utgard
  ([indexed-sprite-measurements.md](./indexed-sprite-measurements.md)). [measured]
- Our uploads cost about 2 to 4 ms per MiB on Mali-450 and T720 (same file). [measured]
- Both open drivers lay textures out tiled and tile on the CPU from a staging copy, and buffers
  stay linear (`mesa: lima_resource.c:208-210,715-760`; `pan_resource.c:1746`). [source-verified]
  The closed driver's conversions are unverified.
- "On Mali-Gxx the driver really struggles with many small texture uploads, and handles fewer,
  larger uploads better" (`webrender: gl.rs`). [source-verified, engine experience]
- Skia disables scratch texture reuse on Mali (`GrGLCaps.cpp:685-686`). [source-verified]

---

## 5. Reading our measurements

Median per frame on the render thread, GLES2 context, Android, `glBufferSubData` on one vertex
buffer per frame, about 60 fps with vsync.

| GPU | Case | Time |
|---|---|---|
| Mali-450, Android 5.1 | 256 B into a 1 MB-scale buffer | ~17 ms |
| Mali-450 | Re-upload ~1 MB of it | ~6-8 ms |
| Mali-450 | 20 KB scene, capacity ~20 KB | ~2.5-3 ms |
| Mali-450 | Same 20 KB, capacity much larger | ~16 ms |
| Mali-T720, Android 8.1 | 256 B into the same buffer | ~3.7 ms |
| Mali-T720 | Re-upload ~1 MB | ~7.5 ms |

**Bottom line: the evidence narrows this to a few mechanisms, and does not decide between them.**
On Mali-450 the data fits "a partial write to a busy buffer is expensive and a whole-buffer write
is not". Arm documents exactly that. Whether the expensive part is a copy, a wait, or page-table
work is not known. The T720 numbers are not explained.

### What the numbers show

These are arithmetic, not mechanism:

1. **Mali-450 cost follows capacity, not bytes.** Same 20 KB, 2.5-3 ms vs 16 ms.
2. **Mali-450 partial costs more than full.** 256 B costs twice what 1 MB costs.
3. **T720 is the opposite.** 256 B costs half of what 1 MB costs.
4. **Full re-upload is similar across GPUs** (6-8 vs 7.5 ms) while partial differs about 4.6x.
5. **16 to 17 ms is one refresh at 60 Hz (16.67 ms).** This is either a coincidence or a clue.
6. **The timer counts waiting.** The experiment timers in `crates/engine-glow/src/lib.rs` use
   `std::time::Instant` around the calls, so blocked time counts as "CPU time" there. If that is
   the timer behind these numbers, they cannot separate work from waiting.

### Candidate mechanisms

**A. Ghost plus copy of the preserved bytes, read from write-combined memory.**
*Label: documented behaviour, source-verified mapping, measured read rates, inferred as the cause.*

- Arm documents the copy ([BP §3.10, §8.1][bp]). The Utgard kernel maps all CPU memory write-combined
  (`utgard/mali_memory.c:226`). Arm documents mapped buffers as uncached for reads ([BP §4.4][bp]).
- Published write-combined reads on Cortex-A7 at 900 MHz: **60.5 MB/s NEON, 200 MB/s ARM, 291 MB/s
  VFP**, against 1312 MB/s for normal memory ([tinymembench on a Raspberry Pi 2][wc]). Not our device
  or CPU; the test devices' CPUs are not verified here. A53/A73 NEON framebuffer reads of about
  66 MB/s were reported in a [forum post][wc2].
- A 1 MiB copy at those rates takes **17.3 ms, 5.2 ms, or 3.6 ms**. If the large capacity in our
  20 KB case was about 1 MB, the slope between the two 20 KB cases is about 13 ms per MB, or about
  77 MB/s. That sits close to the NEON rate. [inferred] The capacity in that run needs confirming.
- Fits observations 1 and 2. A full replacement reads nothing, so it can be cheaper than a tiny patch.
- Weakness 1: a true 17 ms of CPU per frame leaves no room in a 16.67 ms frame. If the frame rate
  stayed at 60 in that run, this cannot be the whole story. Whether it held needs checking.
- Weakness 2: it explains T720 only if the driver copies at 283 MB/s or better (cached mapping, or a
  better copy loop), and then a 1 MB write should take well under 3.7 ms, not 7.5 ms. Partly explained
  at best.

**B. Implicit wait for the GPU or display.**
*Label: documented as a possibility, source-verified in open drivers only, inferred here.*

- Arm lists draining as one of the two options and warns a call "can stall" ([BP §8.1][bp]). lima and
  panfrost do wait in this exact case (§3.2). Dolphin claims Arm's driver does too. Against: Arm says its
  driver avoids blocking ([BP §3.10][bp]).
- Fits observation 5 and weakness 1 of mechanism A. Time spent blocked replaces idle time, so it can sit at
  one refresh without dropping frames. A plain wait for the last frame's GPU work should be shorter than
  a refresh on a light scene, unless that job is held on a window buffer's fence until the display
  releases it. That's plausible but unproven. [inferred]
- Fits observation 1 too: capacity would matter only by deciding whether a write is whole (no wait) or partial
  (wait). So our capacity comparison **does not discriminate A from B**.
- On T720, 3.7 ms could be the remaining GPU time of the previous frame. [inferred]

**C. Page-level copy-on-write in the Utgard kernel.**
*Label: interface source-verified; use by the closed driver unverified.*

- `_mali_ukk_mem_cow` shares unmodified pages, and costs per-page bookkeeping plus a GPU MMU mapping over the whole
  allocation, with on-demand page copies (§2.1). This would scale with capacity, with almost no bulk copying. It
  exists only on Utgard, which could be why Mali-450 and T720 differ. [inferred]
- Would show as system time rather than user time.

**D. Allocation and mapping cost of a new store.**
*Label: inferred.*

- Whole-store re-upload costs 6-8 ms per MB, while our texture uploads cost 2-4 ms per MiB, and streaming 1 MB to
  write-combined memory is only one part of the call. Page allocation and clearing, cache maintenance and mapping are
  per page (§2.1). A likely component of observation 4, and could also explain T720's 7.5 ms, whichever other mechanism
  applies. Also unverified whether "about 1 MB" covered the entire store. If not, the driver may have preserved the rest,
  and these numbers shift.

**E. Different handling of small buffers.**
*Label: unverified.* A size threshold (sub-allocation for small buffers, dedicated pages for large ones) would produce
observation 1. Nothing found confirms it. The "small buffers" practice on the forum thread is from a non-Arm poster and
gives no mechanism.

**Ruled out as the main cause: index scanning.** Arm documents rescans, and they are real (§4), but they follow index
data and draws, not the vertex buffer's capacity. They could add to the fixed part of these numbers if index data changed
in those runs.

### Experiments that would decide

Cheap and repeatable with the current bench. Each lists what the mechanisms predict.

1. **CPU vs wall time.** Time the call with `CLOCK_THREAD_CPUTIME_ID` as well as `Instant`, and take `getrusage(RUSAGE_THREAD)`
   user and system. A: CPU matches wall, mostly user. B: CPU near zero. C: mostly system. Decides most of the question.
2. **Capacity sweep at 256 B**: 32 KB to 4 MB, doubling. A, C: linear. B: flat step above whichever size stops counting as
   whole. E: a jump at a threshold. Run on both GPUs. T720 has no capacity data at all yet.
3. **Idle buffer.** `glFinish`, then the same write. Ghost and wait both vanish. If the cost remains, all of A, B and C are wrong.
4. **Vsync off**, or offscreen with no swap. B shrinks to GPU time, A does not.
5. **Second write in one frame** before any draw. Under A and C only the first pays. Arm's text warns the second may stall.
6. **Round robin N = 2, 3, 4, 8.** Finds the real pipeline depth: the cost should vanish at the first N above it. Checks
   Arm's "typically 3".
7. **Confirm the frame rate** held in the 17 ms runs, and whether the 1 MB case covered the whole store.
8. **Identify the driver and CPU**: `GL_VERSION`, kernel driver version and `/proc/cpuinfo` on both test devices. None of that is
   recorded yet.

---

## 6. Implications for a batched 2D renderer

### Do

- **Replace the whole store when a frame's data changes**, sized to what you write: `glBufferData(target, bytes, data,
  GL_STREAM_DRAW)`. Evidence: Arm [BP §8.1][bp] [documented]; Godot 3, Filament [source-verified]; our 2.5-3 ms case [measured].
  Costs allocation churn and an unstable footprint ([BP §3.10][bp]).
- **Keep capacity near what you write.** A high-water-mark buffer that never shrinks turned 2.5-3 ms into 16 ms on Mali-450.
  [measured]
- **Separate retained from volatile geometry.** A buffer no frame writes pays no ghost or wait, and a small volatile buffer limits
  whatever copy remains. Harris: "volatile resources are separated out from the static resources" ([MP6][mp6]) [documented]. This is the
  "a buffer per run" candidate in [`spec/backlog.md`](../backlog.md). The cost is extra buffer binds and attribute respecification per
  switch, unmeasured here. Measure it before adopting.
- **Use round robin if partial updates must stay.** N = 3 at least ([MP6][mp6]); SDL uses 8. Each buffer needs its own dirty range,
  because a buffer reused N frames later has missed N frames of changes. [inferred] Memory is N times.
- **Upload once per buffer per frame, before the first draw, in one block.** ([MP6][mp6], Filament's warning) [documented]
- **Keep a fixed index buffer for quads when you can**, filled once with the `0,1,2,2,3,0` pattern and created bound to
  `GL_ELEMENT_ARRAY_BUFFER`. LÖVE does this (`createQuadIndexBuffer`). It avoids modified-index rescans ([BP §5.2][bp]) [documented], and
  matches lima's and panfrost's min/max cache [source-verified]. **Check** memory on Arm drivers, because the range cache grew without bound on G52 in one report
  ([ARMSX2][armsx2]) [measured]. Indexed draws with distinct ranges are what populate it. [inferred]
- **Use `glDrawRangeElements` where the context allows it** (GLES 3 and later), to avoid the scan ([BP §5.2][bp], [ARMSX2][armsx2]).
- **Keep vertex ranges local to each draw**, so that the shaded range and geometry memory stay small. (`lima_draw.c:328`, [BP §5.4][bp])
- **Sample directly from a varying on Utgard**, and don't compute coordinates in the fragment shader. Palette lookups are fine from such a
  coordinate. ([lima.rst](#sources), [our measurements](./indexed-sprite-measurements.md)) [source-verified, measured]
- **Declare fragment coordinates that must address large atlases `highp`** on Midgard and later, and accept that Utgard ignores it.
  ([BP §5.7][bp])
- **Disable blending for opaque sprites and draw them first where it's cheap.** This helps from T620 on through FPK, and needs depth on Utgard.
  ([BP §3.4, §7.9][bp]) [documented]
- **Clear whole attachments at the start of each pass; bind each FBO once per frame; finish it before moving on.** ([BP §7.2][bp], [MP2][mp2])
  [documented]
- **Stay under about 500 draws per frame on GLES** ([BP §3.2][bp]). Our measured atlas layouts sit well below this.
- **Measure with both CPU time and wall time.** A wall-clock timer around a GL call cannot tell work from waiting. See §5.

### Avoid

- **Partial `glBufferSubData` into a large store a previous frame read.** Arm says don't ([BP §8.1][bp]). lima and panfrost block
  on it [source-verified]. It costs 16-17 ms on Mali-450 [measured]. This is the current retained-buffer pattern when a layer run changes.
- **Interleaving several `glBufferSubData` calls with draws on one buffer.** On panfrost this copies the whole BO each time
  (`pan_resource.c:1649-1661`). Filament calls it "catastrophically inefficient". [source-verified]
- **Assuming orphaning is the cheap path.** Arm's guidance doesn't name it; its advice is full replacement. Mesa's lima and panfrost allocate
  a new resource. It avoids the preserved copy, not the allocation. [source-verified] An uncached new mapping and allocation may exceed a small
  copy. [inferred]
- **Assuming `STREAM`, `DYNAMIC` or `STATIC` selects a code path.** Neither lima nor panfrost changes buffer handling by hint, and Arm doesn't
  document any effect. Chromium's use of `STREAM_DRAW` is its own switch. [source-verified] Keep `STREAM_DRAW` because it says what you mean.
- **Reading mapped memory** ([BP §4.4][bp]). "Reading from uncached buffers shows up as increased CPU load". [documented]
- **`MAP_INVALIDATE` flags on older drivers** ([BP §3.10][bp]), and assuming unsynchronized maps are honoured without a test ([Dolphin][dolphin]).
- **Client-side arrays as the only path.** Unavailable on WebGL1 and core profile; Arm warns against client-side indices. They remain worth
  measuring for a GLES2-only stream path, since Chromium and Skia use them on Mali and LÖVE on all GLES. Untested here; pair with a fixed
  index buffer to avoid the index copy Arm warns about. [inferred]
- **Rewriting a texture a pending frame reads**, such as a shared palette. ([our measurements](./indexed-sprite-measurements.md), [MP6][mp6])
  [measured, documented]
- **Partial render-target updates on Midgard and Bifrost** (WebRender). [source-verified]
- **`glDiscardFramebufferEXT` on Mali-4xx without testing** (Chromium). [source-verified]
- **Scissored clears, or re-binding an FBO mid-frame.** ([MP2][mp2]) [documented]
- **`glFinish` or `glReadPixels` in a frame** ([BP §3.6][bp]). Our benches use `glFinish`, which hides pipelining: a benched upload never has
  an in-flight reader. [inferred] Use a real swap loop for buffer questions.
- **Very sparse index spans** on Midgard and Bifrost; these can run out of geometry memory ([BP §5.4][bp]). [documented]

---

## 7. Open questions

Not verified:

1. Which mechanism in §5 is at work on Mali-450, and which on T720. Experiments listed there.
2. Whether Arm's closed driver ghosts or drains on partial `glBufferSubData` on each generation, and what decides it. No source separates
   generations, and sources conflict (Arm vs Dolphin).
3. Whether the closed Utgard driver uses the kernel's COW ioctl for buffers.
4. Whether the closed Midgard driver asks for `BASE_MEM_CACHED_CPU` for GL buffers.
5. The closed driver's handling of `glBufferData(NULL)`, of usage hints, and of `glMapBufferOES`.
6. Why Arm recommends `GL_PIXEL_UNPACK_BUFFER` for large `glBufferSubData`.
7. Real pipeline depth on our test devices. Arm says "typically 3".
8. The cost of `glVertexAttribPointer` and buffer binds on the closed driver. This decides whether many small buffers beats one large one.
9. Closed-driver limits on Utgard (varyings, uniforms), and bus width and bandwidth on specific SoCs.
10. CPU core and driver version on both test devices. Only device models and API levels are in hand.
11. The content of "Mali Performance 5" and "Mali Performance 7". Those pages 404 at the URLs tried. They may have direct 2D guidance.
12. What deferred vertex shading changes in practice on 5th Gen.

---

## Sources

**Arm**

- [Arm GPU Best Practices Developer Guide, 101897 issue 10, 2025-01-31][bp] ("BP"; §-numbers refer to this issue)
- [Arm GPU comparison sheet, 2022][sheet]
- Peter Harris, [Mali Performance 6: Efficiently Updating Dynamic Resources, 2015][mp6] ("MP6")
- Peter Harris, [Mali Performance 2: How to Correctly Handle Framebuffers, 2014][mp2] ("MP2")
- Peter Harris, The Mali GPU: An Abstract Machine, [Part 1, 2014][am1], [Part 2, 2014][am2], [Part 3, 2014][am3], [Part 4, 2016][am4]
- Sean Ellis, [Killing Pixels, 2013][fpk]
- [Arm Mali-400 overview][m400], [Arm Mali-450 overview][m450]
- [Arm's forum thread on a Mali-400 MP4 game, Peter Harris reply, undated in the copy fetched][forum]
- [Valhall shader core guide][valhall] (located, not read in full), [Arm 5th Gen announcement][gen5]

**Driver source**

- Mesa at `edd24d050c77`: `src/gallium/drivers/lima/{lima_resource.c,lima_draw.c,lima_screen.c,lima_screen.h,lima_context.h,lima_job.c,lima_bo.c}`,
  `src/gallium/drivers/panfrost/{pan_resource.c,pan_helpers.c,pan_cmdstream.c,pan_bo.c}`, `src/gallium/auxiliary/util/u_transfer.c`,
  `src/mesa/main/bufferobj.c`, `docs/drivers/{lima,panfrost}.rst`. Browse: <https://gitlab.freedesktop.org/mesa/mesa/-/tree/edd24d050c77>
- Linux at `6628e7d4c6b2`: `drivers/gpu/drm/lima/lima_gem.c`, `drivers/gpu/drm/lima/lima_sched.c`, `drivers/gpu/drm/panfrost/{panfrost_gem.c,panfrost_job.c}`.
  Browse: <https://github.com/torvalds/linux/tree/6628e7d4c6b2>
- Arm's kernel drivers in rockchip-linux/kernel at `f39b590ea11d`: `drivers/gpu/arm/mali400/mali/linux/{mali_memory.c,mali_memory_cow.c,mali_memory_os_alloc.c,mali_memory_manager.c}`,
  `drivers/gpu/arm/midgard/{mali_kbase_mem_linux.c,mali_kbase_mem.c,mali_base_kernel.h}`. Browse: <https://github.com/rockchip-linux/kernel/tree/f39b590ea11d>

**Reverse-engineering writeups**

- [Lima driver talk, XDC 2019][lima-talk]
- Alyssa Rosenzweig, [Opening up Mali T720, Collabora, 2019][t720]
- [Panfrost, XDC 2018 slides][pan-xdc] (via search excerpt)

**Engine source**

- Chromium at `0f91637efc2b`: [`gpu/config/gpu_driver_bug_list.json`][crbugs], `gpu/command_buffer/service/buffer_manager.cc`; [CL 12378034][cl]
- Skia at `942afe3464d6`: `src/gpu/ganesh/gl/GrGLCaps.cpp`, `src/gpu/ganesh/gl/GrGLBuffer.cpp`
- ANGLE at `0c9e4e1e8d83`: `src/libANGLE/renderer/gl/renderergl_utils.cpp`
- Filament at `54c63c431977`: `filament/backend/src/opengl/{OpenGLDriver.cpp,OpenGLContext.cpp}`
- WebRender at `e1c924ebad9f`: `webrender/src/device/gl.rs`
- Godot 4 at `b251066` (`.references/godot`) and Godot 3.x at `5e52fb7dc105`; LÖVE at `ef388d4371f5` (`.references/love`); SDL at `d6fbbbe14dd` (`.references/SDL`)

**Reports and measurements**

- [Dolphin PR 6403, 2018][dolphin]
- [ARMSX2 PR 781][armsx2]
- [Luanti fork issue 5, on lima][luanti]
- [tinymembench on Raspberry Pi 2, Cortex-A7, sbc-bench `21eac6f5c2d1`][wc]; [CoreELEC forum post on A53/A73 reads][wc2]
- [Mali-400 extension dump, Stack Overflow mirror][extdump]
- This repository: [`indexed-sprite-measurements.md`](./indexed-sprite-measurements.md), and the bench numbers quoted in §5 (supplied for this document, not otherwise recorded)

[bp]: https://documentation-service.arm.com/static/67a62b17091bfc3e0a947695
[sheet]: https://documentation-service.arm.com/static/620e22c90ca305732a3a5dd0
[mp6]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-performance-6-efficiently-updating-dynamic-resources
[mp2]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-performance-2-how-to-correctly-handle-framebuffers
[am1]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/the-mali-gpu-an-abstract-machine-part-1---frame-pipelining
[am2]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/the-mali-gpu-an-abstract-machine-part-2---tile-based-rendering
[am3]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/the-mali-gpu-an-abstract-machine-part-3---the-midgard-shader-core
[am4]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/the-mali-gpu-an-abstract-machine-part-4---the-bifrost-shader-core
[fpk]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/killing-pixels---a-new-optimization-for-shading-on-arm-mali-gpus
[m400]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/arm-mali-400-overview
[m450]: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/arm-mali-450-overview
[forum]: https://community.arm.com/developer/tools-software/graphics/f/discussions/8452/why-my-3d-game-is-slow-only-on-arm-mali-gpu
[valhall]: https://documentation-service.arm.com/static/634000a34c59b30b517732fc
[gen5]: https://developer.arm.com/community/arm-community-blogs/b/announcements/posts/arm-gpus-built-on-new-fifth-gen-architecture
[lima-talk]: https://lpc.events/event/5/contributions/328/attachments/420/670/lima.pdf
[t720]: https://collabora.com/news-and-blog/blog/2019/12/20/opening-up-mali-t720
[pan-xdc]: https://webcf.waybackmachine.org/web/20210615031847/https:/xdc2018.x.org/slides/Panfrost-XDC_2018.pdf
[crbugs]: https://github.com/chromium/chromium/blob/0f91637efc2b/gpu/config/gpu_driver_bug_list.json
[cl]: https://codereview.chromium.org/12378034/
[dolphin]: https://github.com/dolphin-emu/dolphin/pull/6403
[armsx2]: https://github.com/ARMSX2/ARMSX2/pull/781
[luanti]: https://github.com/alvesmaicon/luanti/issues/5
[wc]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3MGs.txt
[wc2]: https://discourse.coreelec.org/t/s922x-ugoos-am6b-device-tree-performance-efficiency-testing-needed/52692?page=17
[extdump]: https://dev.library.kiwix.org/content/stackoverflow_en_nopic_2021-08/questions/3881197/opengl-es-2-0-extensions-on-android-devices
